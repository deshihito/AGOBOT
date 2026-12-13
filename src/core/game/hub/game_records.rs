//! ソロゲーム（フラッシュ暗算・数字当て）の個人記録。
//!
//! これまで両ゲームとも結果がその場で消え、繰り返し遊ぶ動機が無かった。
//! ここでは「自分の記録」だけを持つ軽量ストアを用意する（ランキングは持たない）。
//!
//! - フラッシュ暗算: 設定（個数・桁数・間隔）ごとに プレイ数 / 正解数 / 連続正解ベスト
//! - 数字当て: プレイ数 / 勝利数 / 総賭け額 / 総収支（残高への実際の増減の合計）
//!
//! 保存は core/support/usage_stats/usage_stats.py と同じ流儀の専用 JSON（既定 ``data/game_records.json``、
//! 環境変数 ``GAME_RECORDS_PATH`` で変更可）。毎回は書かず、一定件数ごと／一定時間
//! ごとにまとめて書き出す。記録の失敗でゲーム本体を壊さないよう、呼び出し側では
//! ``*_safely`` 系を使う。

use std::collections::HashMap;

use std::path::PathBuf;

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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
fn __xlate_group_digits(__int_part: &str, __sep: char) -> String {
    let __neg = __int_part.starts_with('-');
    let __digits = if __neg { &__int_part[1..] } else { __int_part };
    let mut __out = String::new();
    if __neg {
        __out.push('-');
    }
    for (__i, __c) in __digits.chars().enumerate() {
        if __i > 0 && (__digits.len() - __i) % 3 == 0 {
            __out.push(__sep);
        }
        __out.push(__c);
    }
    __out
}
struct __XlateSpec {
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    zero: bool,
    width: usize,
    grouping: Option<char>,
    precision: Option<usize>,
    ty: Option<char>,
}
fn __xlate_parse_spec(__spec: &str) -> __XlateSpec {
    let __chars: Vec<char> = __spec.chars().collect();
    let mut __i = 0usize;
    let mut __fill = ' ';
    let mut __align = None;
    if __chars.len() >= 2 && matches!(__chars[1], '<' | '>' | '=' | '^') {
        __fill = __chars[0];
        __align = Some(__chars[1]);
        __i = 2;
    } else if !__chars.is_empty() && matches!(__chars[0], '<' | '>' | '=' | '^') {
        __align = Some(__chars[0]);
        __i = 1;
    }
    let mut __sign = None;
    if __i < __chars.len() && matches!(__chars[__i], '+' | '-' | ' ') {
        __sign = Some(__chars[__i]);
        __i += 1;
    }
    if __i < __chars.len() && __chars[__i] == '#' {
        __i += 1;
    }
    let mut __zero = false;
    if __i < __chars.len() && __chars[__i] == '0' {
        __zero = true;
        __i += 1;
    }
    let mut __width = 0usize;
    while __i < __chars.len() && __chars[__i].is_ascii_digit() {
        __width = __width * 10 + (__chars[__i] as usize - '0' as usize);
        __i += 1;
    }
    let mut __grouping = None;
    if __i < __chars.len() && matches!(__chars[__i], ',' | '_') {
        __grouping = Some(__chars[__i]);
        __i += 1;
    }
    let mut __precision = None;
    if __i < __chars.len() && __chars[__i] == '.' {
        __i += 1;
        let mut __p = 0usize;
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __p = __p * 10 + (__chars[__i] as usize - '0' as usize);
            __i += 1;
        }
        __precision = Some(__p);
    }
    let __ty = if __i < __chars.len() {
        Some(__chars[__i])
    } else {
        None
    };
    __XlateSpec {
        fill: __fill,
        align: __align,
        sign: __sign,
        zero: __zero,
        width: __width,
        grouping: __grouping,
        precision: __precision,
        ty: __ty,
    }
}
fn __xlate_pad_spec(__body: String, __sp: &__XlateSpec, __numeric: bool) -> String {
    let __len = __body.chars().count();
    if __sp.width <= __len {
        return __body;
    }
    let __pad = __sp.width - __len;
    let __align = __sp.align.unwrap_or(if __numeric { '>' } else { '<' });
    if __sp.zero && __sp.align.is_none() && __numeric {
        let __sign_len =
            if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                1
            } else {
                0
            };
        return format!(
            "{}{}{}",
            &__body[..__sign_len],
            "0".repeat(__pad),
            &__body[__sign_len..]
        );
    }
    match __align {
        '<' => format!("{}{}", __body, __sp.fill.to_string().repeat(__pad)),
        '^' => {
            let __left = __pad / 2;
            format!(
                "{}{}{}",
                __sp.fill.to_string().repeat(__left),
                __body,
                __sp.fill.to_string().repeat(__pad - __left)
            )
        }
        '=' if __numeric => {
            let __sign_len =
                if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                    1
                } else {
                    0
                };
            format!(
                "{}{}{}",
                &__body[..__sign_len],
                __sp.fill.to_string().repeat(__pad),
                &__body[__sign_len..]
            )
        }
        _ => format!("{}{}", __sp.fill.to_string().repeat(__pad), __body),
    }
}
fn __xlate_apply_sign(__body: String, __neg: bool, __sp: &__XlateSpec) -> String {
    if __neg {
        format!("-{}", __body)
    } else {
        match __sp.sign {
            Some('+') => format!("+{}", __body),
            Some(' ') => format!(" {}", __body),
            _ => __body,
        }
    }
}
fn __xlate_group_body(__body: &str, __sp: &__XlateSpec) -> String {
    if let Some(__sep) = __sp.grouping {
        let (__int, __rest) = match __body.find('.') {
            Some(__p) => (&__body[..__p], &__body[__p..]),
            None => (__body, ""),
        };
        format!("{}{}", __xlate_group_digits(__int, __sep), __rest)
    } else {
        __body.to_string()
    }
}
fn __xlate_pyformat_f64(__v: f64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('g');
    if __v.is_nan() {
        let __body = if __ty.is_uppercase() { "NAN" } else { "nan" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    if __v.is_infinite() {
        let __body = if __ty.is_uppercase() { "INF" } else { "inf" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    let __neg = __v.is_sign_negative();
    let __a = __v.abs();
    let __body = match __ty {
        'f' | 'F' => {
            let __p = __sp.precision.unwrap_or(6);
            __xlate_group_body(&format!("{:.*}", __p, __a), &__sp)
        }
        '%' => {
            let __p = __sp.precision.unwrap_or(6);
            format!(
                "{}%",
                __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp)
            )
        }
        'e' | 'E' => {
            let __p = __sp.precision.unwrap_or(6);
            let __raw = format!("{:.*e}", __p, __a);
            let (__mant, __exp) = __raw.split_once('e').unwrap();
            let __exp: i32 = __exp.parse().unwrap_or(0);
            format!(
                "{}{}{}{:02}",
                __mant,
                if __ty == 'E' { 'E' } else { 'e' },
                if __exp < 0 { '-' } else { '+' },
                __exp.abs()
            )
        }
        _ => {
            // 'g' / 'G' / default
            let __p = __sp.precision.unwrap_or(6).max(1);
            if __a == 0.0 {
                "0".to_string()
            } else {
                let __exp = __a.log10().floor() as i32;
                if __exp < -4 || __exp >= __p as i32 {
                    let __raw = format!("{:.*e}", __p - 1, __a);
                    let (__mant, __e) = __raw.split_once('e').unwrap();
                    let __mant = __mant.trim_end_matches('0').trim_end_matches('.');
                    let __e: i32 = __e.parse().unwrap_or(0);
                    format!(
                        "{}{}{}{:02}",
                        __mant,
                        if __ty == 'G' { 'E' } else { 'e' },
                        if __e < 0 { '-' } else { '+' },
                        __e.abs()
                    )
                } else {
                    let __dec = (__p as i32 - 1 - __exp).max(0) as usize;
                    let __raw = format!("{:.*}", __dec, __a);
                    let __trimmed = if __raw.contains('.') {
                        __raw
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    } else {
                        __raw
                    };
                    __xlate_group_body(&__trimmed, &__sp)
                }
            }
        }
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_i64(__v: i64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('d');
    if matches!(__ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') {
        return __xlate_pyformat_f64(__v as f64, __spec);
    }
    let __neg = __v < 0;
    let __a = (__v as i128).unsigned_abs() as u64;
    let __body = match __ty {
        'x' => format!("{:x}", __a),
        'X' => format!("{:X}", __a),
        'o' => format!("{:o}", __a),
        'b' => format!("{:b}", __a),
        'c' => char::from_u32(__a as u32)
            .map(|__c| __c.to_string())
            .unwrap_or_default(),
        _ => __xlate_group_body(&__a.to_string(), &__sp),
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_str(__v: &str, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __body: String = match __sp.precision {
        Some(__p) => __v.chars().take(__p).collect(),
        None => __v.to_string(),
    };
    __xlate_pad_spec(__body, &__sp, false)
}

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.game_records"))
}

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GAME_RECORDS_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

pub fn flash_setting_key(count: i64, digits: i64, interval: f64) -> String {
    format!(
        "{}:{}:{}",
        (count as i64),
        (digits as i64),
        __xlate_pyformat_f64((interval as f64), "g")
    )
}

pub fn _clean_flash(raw: &Value) -> HashMap<String, HashMap<String, HashMap<String, i64>>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, HashMap<String, i64>>> = HashMap::new();
    for (user_id, settings) in raw.as_object().unwrap().iter() {
        if !(settings.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in settings.as_object().unwrap().iter() {
            if (entry.is_object()) {
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("correct").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "correct")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_streak").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "best_streak")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("streak").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "streak")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out.insert(format!("{}", user_id), cleaned);
    }
    out
}

pub fn _clean_wordle_daily(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (date_key, users) in raw.as_object().unwrap().iter() {
        if !(users.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (user_id, entry) in users.as_object().unwrap().iter() {
            if (entry.is_object()) {
                cleaned[format!("{}", user_id)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("guild_id").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "guild_id")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("attempts").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "attempts")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("won").to_string(),
                                serde_json::to_value(&(__truthy(&(__get(&entry, "won"))))).unwrap(),
                            ),
                            (
                                ("winning_guess").to_string(),
                                serde_json::to_value(
                                    &(__truthy(&(__get(&entry, "winning_guess")))),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", date_key)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_sweeper(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (user_id, difficulties) in raw.as_object().unwrap().iter() {
        if !(difficulties.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in difficulties.as_object().unwrap().iter() {
            if (entry.is_object()) {
                let mut best = __get(&entry, "best_seconds");
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("clears").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "clears")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_seconds").to_string(),
                                serde_json::to_value(
                                    &(if __truthy(&(best)) {
                                        serde_json::to_value(&(best as f64)).unwrap()
                                    } else {
                                        {
                                            let _ = (());
                                            serde_json::Value::Null
                                        }
                                    }),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", user_id)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_highlow(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_streak").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "best_streak")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("total_correct").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "total_correct")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_g2048(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_score").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "best_score")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_tile").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "best_tile")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("clears").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "clears")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_sudoku(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (user_id, difficulties) in raw.as_object().unwrap().iter() {
        if !(difficulties.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in difficulties.as_object().unwrap().iter() {
            if (entry.is_object()) {
                let mut best = __get(&entry, "best_seconds");
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("clears").to_string(),
                                serde_json::to_value(
                                    &({
                                        let __v = (__get(&entry, "clears")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_seconds").to_string(),
                                serde_json::to_value(
                                    &(if __truthy(&(best)) {
                                        serde_json::to_value(&(best as f64)).unwrap()
                                    } else {
                                        {
                                            let _ = (());
                                            serde_json::Value::Null
                                        }
                                    }),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", user_id)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_twochoice(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("sessions").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "sessions")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("votes").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "votes")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("minority").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "minority")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_coop(raw: &Value, fields: Vec<String>) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                fields
                    .iter()
                    .map(|f| {
                        (
                            (*f).clone(),
                            ({
                                let __v = (__get(&entry, &(*f))).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::to_value(&(0)).unwrap()
                                }
                            } as i64),
                        )
                    })
                    .collect::<std::collections::HashMap<_, _>>(),
            );
        }
    }
    out
}

pub fn _clean_guess(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("wins").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "wins")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("total_bet").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "total_bet")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                        (
                            ("net").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = (__get(&entry, "net")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                } as i64),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

#[derive(Clone)]
pub struct GameRecordsStore {
    pub _path: PathBuf,
    pub _flush_every: i64,
    pub _flush_interval: f64,
    pub _lock: std::sync::Arc<__XlateLock>,
    pub _dirty: i64,
    pub _last_flush: f64,
    pub _data: Value,
}
impl GameRecordsStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _path: std::path::PathBuf::new(),
            _flush_every: 0i64,
            _flush_interval: 0.0f64,
            _lock: __XlateLock::new(),
            _dirty: 0i64,
            _last_flush: 0.0f64,
            _data: serde_json::Value::Null,
        }
    }
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): path (core/game/hub/game_records.py:199:4)
    pub fn _load(&self) -> Value {
        let mut empty = serde_json::Value::Object(
            vec![
                (
                    ("flash").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("guess").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sweeper").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("wordle_daily").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("highlow").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("g2048").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sudoku").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("nonogram").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("twochoice").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("justone").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("ito").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("hanabi").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("wirecut").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("yotsuba").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut raw = self._read_raw();
        if !(raw.is_object()) {
            return empty;
        }
        serde_json::Value::Object(
            vec![
                (
                    ("flash").to_string(),
                    serde_json::to_value(&(_clean_flash(__get(&raw, "flash")))).unwrap(),
                ),
                (
                    ("guess").to_string(),
                    serde_json::to_value(&(_clean_guess(__get(&raw, "guess")))).unwrap(),
                ),
                (
                    ("sweeper").to_string(),
                    (_clean_sweeper(__get(&raw, "sweeper"))).clone(),
                ),
                (
                    ("wordle_daily").to_string(),
                    (_clean_wordle_daily(__get(&raw, "wordle_daily"))).clone(),
                ),
                (
                    ("highlow").to_string(),
                    serde_json::to_value(&(_clean_highlow(__get(&raw, "highlow")))).unwrap(),
                ),
                (
                    ("g2048").to_string(),
                    serde_json::to_value(&(_clean_g2048(__get(&raw, "g2048")))).unwrap(),
                ),
                (
                    ("sudoku").to_string(),
                    (_clean_sudoku(__get(&raw, "sudoku"))).clone(),
                ),
                (
                    ("nonogram").to_string(),
                    (_clean_sudoku(__get(&raw, "nonogram"))).clone(),
                ),
                (
                    ("twochoice").to_string(),
                    serde_json::to_value(&(_clean_twochoice(__get(&raw, "twochoice")))).unwrap(),
                ),
                (
                    ("justone").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "justone"),
                            (
                                "plays".to_string(),
                                "best_successes".to_string(),
                                "total_successes".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("ito").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "ito"),
                            ("plays".to_string(), "clears".to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("hanabi").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "hanabi"),
                            (
                                "plays".to_string(),
                                "best_score".to_string(),
                                "total_score".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("wirecut").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "wirecut"),
                            ("plays".to_string(), "clears".to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("yotsuba").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "yotsuba"),
                            (
                                "plays".to_string(),
                                "best_score".to_string(),
                                "total_score".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn _read_raw(&self) -> Value {
        if self._path == _DEFAULT_PATH {
            return (crate::core::support::data_paths::load_migrated(
                &(self._path),
                &(_STRAY_PATH),
                true,
            ))
            .unwrap();
        }
        (crate::core::support::data_paths::read_json(&(self._path))).unwrap()
    }
    pub fn flush(&self) {
        let __lock_0 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut payload = self._data.clone();
        self._dirty = 0;
        self._last_flush = __xlate_monotonic();
        drop(__lock_0);
        {
            let __r = if true {
                std::fs::create_dir_all(
                    &self
                        ._path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .to_path_buf(),
                )
            } else {
                std::fs::create_dir(
                    &self
                        ._path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .to_path_buf(),
                )
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        let mut tmp = self._path.with_extension(
            format!(
                "{}{}",
                self._path
                    .extension()
                    .map(|__s| format!(".{}", __s.to_string_lossy()))
                    .unwrap_or_default(),
                ".tmp"
            )
            .trim_start_matches('.'),
        );
        {
            let __s = &serde_json::to_string(&payload).unwrap();
            std::fs::write(&tmp, __s).unwrap();
            __s.chars().count() as i64
        };
        std::fs::rename(&tmp, &self._path).unwrap();
    }
    pub fn _maybe_flush(&self) {
        if self._dirty >= self._flush_every
            || (self._dirty > 0 && __xlate_monotonic() - self._last_flush >= self._flush_interval)
        {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<()> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_1 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        self.flush();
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger()
                                            .debug(&format!("{}", "game records flush failed"));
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
                    return;
                }
            }
        }
    }
    pub fn record_flash(
        &self,
        user_id: i64,
        count: i64,
        digits: i64,
        interval: f64,
        correct: bool,
    ) -> Value {
        let mut key = flash_setting_key(count, digits, interval);
        let __lock_5 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (((self._data)
            .get("flash")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "flash")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(vec![].into_iter().collect()))
        .clone())
        .as_object_mut()
        .unwrap()
        .entry(key)
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("correct").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_streak").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (("streak").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        let mut best_updated = false;
        if correct {
            (entry)
                .get("correct")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "correct")))
                .clone() += 1;
            (entry)
                .get("streak")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "streak")))
                .clone() += 1;
            if (entry)
                .get("streak")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "streak")))
                .clone()
                > (entry)
                    .get("best_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_streak")))
                    .clone()
            {
                entry["best_streak"] = serde_json::to_value(
                    &((entry)
                        .get("streak")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "streak")))
                        .clone()),
                )
                .unwrap();
                best_updated = true;
            }
        } else {
            entry["streak"] = serde_json::to_value(&(0)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_5);
        self._maybe_flush();
        result
    }
    pub fn get_flash(
        &self,
        user_id: i64,
        count: i64,
        digits: i64,
        interval: f64,
    ) -> Option<HashMap<String, i64>> {
        let mut key = flash_setting_key(count, digits, interval);
        let __lock_6 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &__get_or(
                &(self._data)
                    .get("flash")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "flash")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &key,
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_6);
    }
    pub fn record_guess(
        &self,
        user_id: String,
        bet: i64,
        won: bool,
        delta: i64,
    ) -> HashMap<String, i64> {
        let __lock_7 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("guess")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guess")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("wins").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("total_bet").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (("net").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("wins")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wins")))
            .clone() += if won { 1 } else { 0 };
        (entry)
            .get("total_bet")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_bet")))
            .clone() += (bet as i64);
        (entry)
            .get("net")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "net")))
            .clone() += (delta as i64);
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_7);
        self._maybe_flush();
        result
    }
    // UNIMPLEMENTED: function `record_highlow` has unannotated parameter(s): user_id (core/game/hub/game_records.py:311:4)
    pub fn get_highlow(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_8 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("highlow")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "highlow")))
                .clone(),
            &format!("{}", user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_8);
    }
    // UNIMPLEMENTED: function `record_2048` has unannotated parameter(s): user_id (core/game/hub/game_records.py:333:4)
    // UNIMPLEMENTED: function `get_2048` has unannotated parameter(s): user_id (core/game/hub/game_records.py:352:4)
    // UNIMPLEMENTED: function `_record_timed` has unannotated parameter(s): user_id (core/game/hub/game_records.py:358:4)
    // UNIMPLEMENTED: function `record_sudoku` has unannotated parameter(s): user_id (core/game/hub/game_records.py:376:4)
    pub fn get_sudoku(&self, user_id: i64, difficulty: String) -> Option<Value> {
        let __lock_9 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &__get_or(
                &(self._data)
                    .get("sudoku")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sudoku")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &format!("{}", difficulty),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_9);
    }
    // UNIMPLEMENTED: function `record_nonogram` has unannotated parameter(s): user_id (core/game/hub/game_records.py:384:4)
    // UNIMPLEMENTED: function `get_nonogram` has unannotated parameter(s): user_id (core/game/hub/game_records.py:387:4)
    // UNIMPLEMENTED: function `record_twochoice` has unannotated parameter(s): user_id (core/game/hub/game_records.py:393:4)
    // UNIMPLEMENTED: function `get_twochoice` has unannotated parameter(s): user_id (core/game/hub/game_records.py:407:4)
    // UNIMPLEMENTED: function `record_sweeper` has unannotated parameter(s): user_id (core/game/hub/game_records.py:413:4)
    pub fn get_sweeper(&self, user_id: i64, difficulty: String) -> Option<Value> {
        let __lock_10 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &__get_or(
                &(self._data)
                    .get("sweeper")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sweeper")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &format!("{}", difficulty),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_10);
    }
    pub fn _daily_better(new: &Value, old: &Value) -> bool {
        if (new)
            .get("won")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
            .clone()
            != (old)
                .get("won")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
                .clone()
        {
            return ((new)
                .get("won")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
                .clone())
            .as_bool()
            .unwrap();
        }
        (new)
            .get("attempts")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "attempts")))
            .clone()
            < (old)
                .get("attempts")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "attempts")))
                .clone()
    }
    // UNIMPLEMENTED: function `record_wordle_daily` has unannotated parameter(s): user_id, guild_id (core/game/hub/game_records.py:444:4)
    // UNIMPLEMENTED: function `wordle_daily_for` has unannotated parameter(s): guild_id (core/game/hub/game_records.py:461:4)
    pub fn get_guess(&self, user_id: &Value) -> Option<HashMap<String, i64>> {
        let __lock_11 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("guess")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guess")))
                .clone(),
            &__str_of(&user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_11);
    }
    pub fn record_justone(&self, user_id: i64, successes: i64) -> Value {
        let __lock_12 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("justone")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "justone")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_successes").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_successes").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_successes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_successes")))
            .clone() += (successes as i64);
        let mut best_updated = (successes as i64)
            > (entry)
                .get("best_successes")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_successes")))
                .clone();
        if best_updated {
            entry["best_successes"] = serde_json::to_value(&(successes as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_12);
        self._maybe_flush();
        result
    }
    pub fn get_justone(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_13 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("justone")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "justone")))
                .clone(),
            &format!("{}", user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_13);
    }
    pub fn record_ito(&self, user_id: i64, clears: i64, rounds: i64) -> Value {
        let __lock_14 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("ito")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "ito")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("clears").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("clears")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clears")))
            .clone() += (clears as i64);
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_14);
        self._maybe_flush();
        result
    }
    // UNIMPLEMENTED: function `get_ito` has unannotated parameter(s): user_id (core/game/hub/game_records.py:506:4)
    pub fn record_hanabi(&self, user_id: i64, score: i64) -> Value {
        let __lock_15 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("hanabi")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hanabi")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_score")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_score")))
            .clone() += (score as i64);
        let mut best_updated = (score as i64)
            > (entry)
                .get("best_score")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_score")))
                .clone();
        if best_updated {
            entry["best_score"] = serde_json::to_value(&(score as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_15);
        self._maybe_flush();
        result
    }
    pub fn get_hanabi(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_16 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("hanabi")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hanabi")))
                .clone(),
            &format!("{}", user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_16);
    }
    pub fn record_wirecut(&self, user_id: i64, cleared: bool) -> Value {
        let __lock_17 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("wirecut")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wirecut")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("clears").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        if cleared {
            (entry)
                .get("clears")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clears")))
                .clone() += 1;
        }
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_17);
        self._maybe_flush();
        result
    }
    pub fn get_wirecut(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_18 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("wirecut")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wirecut")))
                .clone(),
            &format!("{}", user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_18);
    }
    pub fn record_yotsuba(&self, user_id: i64, score: i64) -> Value {
        let __lock_19 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("yotsuba")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "yotsuba")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_score")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_score")))
            .clone() += (score as i64);
        let mut best_updated = (score as i64)
            > (entry)
                .get("best_score")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_score")))
                .clone();
        if best_updated {
            entry["best_score"] = serde_json::to_value(&(score as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_19);
        self._maybe_flush();
        result
    }
    pub fn get_yotsuba(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_20 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = __get(
            &(self._data)
                .get("yotsuba")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "yotsuba")))
                .clone(),
            &format!("{}", user_id),
        );
        return if entry.is_some() {
            serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null)
        } else {
            ()
        };
        drop(__lock_20);
    }
}

pub fn format_flash_line(entry: &Value, count: i64, digits: i64, interval: f64) -> String {
    let mut plays = ({
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut correct = ({
        let __v = (__get(&entry, "correct")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut rate = if (plays != 0) {
        __truediv((correct as f64) * 100.0, (plays as f64))
    } else {
        0.0
    };
    let mut line = format!(
        "📊 この設定（{}個・{}桁・{}秒）の記録: {}回中{}回正解（正答率 {}%）／連続正解ベスト {}回",
        count,
        digits,
        __xlate_pyformat_f64(interval, "g"),
        plays,
        correct,
        __xlate_pyformat_f64(rate, ".0f"),
        ({
            let __v = (__get(&entry, "best_streak")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64)
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 連続正解の自己ベスト更新！");
    }
    line
}

pub fn format_guess_stats(entry: &Value) -> String {
    let mut plays = ({
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut wins = ({
        let __v = (__get(&entry, "wins")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut rate = if (plays != 0) {
        __truediv((wins as f64) * 100.0, (plays as f64))
    } else {
        0.0
    };
    format!(
        "{}回中{}勝（勝率 {}%）／総収支 {} ago／総賭け額 {} ago",
        plays,
        wins,
        __xlate_pyformat_f64(rate, ".0f"),
        __xlate_pyformat_i64(
            ({
                let __v = (__get(&entry, "net")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            } as i64),
            "+,"
        ),
        __xlate_pyformat_i64(
            ({
                let __v = (__get(&entry, "total_bet")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            } as i64),
            ","
        )
    )
}

pub fn __global__shared() -> &'static std::sync::Mutex<Option<GameRecordsStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GameRecordsStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn shared() -> GameRecordsStore {
    if __global__shared().lock().unwrap().clone().is_none() {
        *__global__shared().lock().unwrap() = Some(GameRecordsStore::new((), 20, 60.0));
    }
    (__global__shared().lock().unwrap().clone()).unwrap()
}

pub fn record_flash_safely(
    user_id: i64,
    count: i64,
    digits: i64,
    interval: f64,
    correct: bool,
) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_22: Option<Option<Value>> = None;
        let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_21 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(
                    shared().record_flash(user_id, count, digits, interval, correct),
                ));
                None
            }));
        match __try_res_21 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_22 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_24 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "flash record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_24 {
                            Ok(__hr) => {
                                __try_ret_22 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_23 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_23 = Some(__payload);
                    }
                } else {
                    __try_pend_23 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_23 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_22 {
            return __v;
        }
    }
    unreachable!();
}

// UNIMPLEMENTED: function `record_sweeper_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:616:0)

pub fn format_sweeper_line(entry: &Value, difficulty_label: String) -> String {
    let mut plays = ({
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut clears = ({
        let __v = (__get(&entry, "clears")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut best = __get(&entry, "best_seconds");
    let mut best_text = if __truthy(&(best)) {
        format!("{}秒", todo!("UNIMPLEMENTED: f-string format spec `.1f` on a value whose type is not statically known is unsupported"))
    } else {
        "―".to_string()
    };
    let mut line = format!(
        "📊 {}の記録: {}回中{}回クリア／ベストタイム {}",
        difficulty_label, plays, clears, best_text
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 ベストタイム更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_wordle_daily_safely` has unannotated parameter(s): user_id, guild_id (core/game/hub/game_records.py:637:0)

// UNIMPLEMENTED: function `record_highlow_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:647:0)

pub fn format_highlow_line(entry: &Value, streak: i64) -> String {
    let mut line = format!(
        "📊 今回: 連続{}回正解／通算 {}プレイ・連続正解ベスト {}回",
        streak,
        ({
            let __v = (__get(&entry, "plays")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64),
        ({
            let __v = (__get(&entry, "best_streak")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64)
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 連続正解の自己ベスト更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_2048_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:665:0)

pub fn format_2048_line(entry: &Value, score: i64, max_tile: i64) -> String {
    let mut line = format!(
        "📊 今回: スコア {}・最大タイル {}／ベストスコア {}・最大タイル記録 {}（{}プレイ）",
        score,
        max_tile,
        ({
            let __v = (__get(&entry, "best_score")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64),
        ({
            let __v = (__get(&entry, "best_tile")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64),
        ({
            let __v = (__get(&entry, "plays")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as i64)
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 スコアの自己ベスト更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_sudoku_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:682:0)

// UNIMPLEMENTED: function `record_nonogram_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:690:0)

pub fn format_timed_line(entry: &Value, label: String) -> String {
    let mut plays = ({
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut clears = ({
        let __v = (__get(&entry, "clears")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    } as i64);
    let mut best = __get(&entry, "best_seconds");
    let mut best_text = if __truthy(&(best)) {
        format!("{}秒", todo!("UNIMPLEMENTED: f-string format spec `.1f` on a value whose type is not statically known is unsupported"))
    } else {
        "―".to_string()
    };
    let mut line = format!(
        "📊 {}の記録: {}回中{}回クリア／ベストタイム {}",
        label, plays, clears, best_text
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 ベストタイム更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_twochoice_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:710:0)

pub fn record_justone_safely(user_id: i64, successes: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_26: Option<Option<Value>> = None;
        let mut __try_pend_27: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_25 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_justone(user_id, successes)));
                None
            }));
        match __try_res_25 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_26 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_28 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "justone record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_28 {
                            Ok(__hr) => {
                                __try_ret_26 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_27 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_27 = Some(__payload);
                    }
                } else {
                    __try_pend_27 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_27 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_26 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_ito_safely(user_id: i64, clears: i64, rounds: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_30: Option<Option<Value>> = None;
        let mut __try_pend_31: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_29 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_ito(user_id, clears, rounds)));
                None
            }));
        match __try_res_29 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_30 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_32 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "ito record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_32 {
                            Ok(__hr) => {
                                __try_ret_30 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_31 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_31 = Some(__payload);
                    }
                } else {
                    __try_pend_31 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_31 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_30 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_hanabi_safely(user_id: i64, score: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_34: Option<Option<Value>> = None;
        let mut __try_pend_35: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_33 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_hanabi(user_id, score)));
                None
            }));
        match __try_res_33 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_34 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_36 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "hanabi record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_36 {
                            Ok(__hr) => {
                                __try_ret_34 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_35 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_35 = Some(__payload);
                    }
                } else {
                    __try_pend_35 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_35 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_34 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_wirecut_safely(user_id: i64, cleared: bool) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_38: Option<Option<Value>> = None;
        let mut __try_pend_39: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_37 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_wirecut(user_id, cleared)));
                None
            }));
        match __try_res_37 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_38 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_40 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "wirecut record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_40 {
                            Ok(__hr) => {
                                __try_ret_38 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_39 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_39 = Some(__payload);
                    }
                } else {
                    __try_pend_39 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_39 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_38 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_yotsuba_safely(user_id: i64, score: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_42: Option<Option<Value>> = None;
        let mut __try_pend_43: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_41 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_yotsuba(user_id, score)));
                None
            }));
        match __try_res_41 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_42 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_44 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "yotsuba record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_44 {
                            Ok(__hr) => {
                                __try_ret_42 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_43 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_43 = Some(__payload);
                    }
                } else {
                    __try_pend_43 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_43 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_42 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_guess_safely(
    user_id: String,
    bet: i64,
    won: bool,
    delta: i64,
) -> Option<HashMap<String, i64>> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_46: Option<Option<HashMap<String, i64>>> = None;
        let mut __try_pend_47: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_45 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<HashMap<String, i64>>> {
                return Some(Some(shared().record_guess(user_id, bet, won, delta)));
                None
            },
        ));
        match __try_res_45 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_46 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_48 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<HashMap<String, i64>>> {
                                __data_logger().debug(&format!("{}", "guess record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_48 {
                            Ok(__hr) => {
                                __try_ret_46 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_47 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_47 = Some(__payload);
                    }
                } else {
                    __try_pend_47 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_47 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_46 {
            return __v;
        }
    }
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("game_records.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("game_records.py"),
            "game_records.json".to_string(),
        );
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
