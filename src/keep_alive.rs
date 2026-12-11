//! Botの稼働確認と、Webから呼び出す内部API。

use std::collections::HashMap;

use std::path::PathBuf;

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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import collections (mapped)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (keep_alive.py:6:0)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (keep_alive.py:7:0)

// UNIMPLEMENTED: import `hmac` has no Rust mapping (keep_alive.py:8:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (keep_alive.py:13:0)

// UNIMPLEMENTED: import `shutil` has no Rust mapping (keep_alive.py:14:0)

// import subprocess (mapped)

// import tempfile (mapped)

// import time (mapped)

// import pathlib (mapped)

// import threading (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (keep_alive.py:22:0)

// UNIMPLEMENTED: import `requests` has no Rust mapping (keep_alive.py:23:0)

// UNIMPLEMENTED: import `flask` has no Rust mapping (keep_alive.py:24:0)

// project import `core.general.ai` resolved via crate::

pub fn __data__used_nonces() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__hls_last_access() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__video_status() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub fn __data__video_errors() -> &'static HashMap<String, (f64, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub const _next_nonce_cleanup: f64 = 0.0;

pub const _WINDOW_SECONDS: i64 = 60;

pub const _MAX_REQUESTS_PER_WINDOW: i64 = 8;

pub const _ACTIVITY_MAX_REQUESTS_PER_WINDOW: i64 = 45;

pub const _SIGNATURE_TTL_SECONDS: i64 = 60;

pub const _HLS_ERROR_COOLDOWN_SECONDS: i64 = 20;

pub const _WORKER_RETRY_AFTER_SECONDS: i64 = 30;

pub const _worker_down_until: f64 = 0.0;

pub const _HLS_MANIFEST_WAIT_SECONDS: i64 = 25;

pub fn _media_worker_configured() -> bool {
    ({
        let __v = (std::env::var(&"ACTIVITY_MEDIA_WORKER_URL").ok()).clone();
        if __v.is_some() {
            std::env::var(&"ACTIVITY_MEDIA_WORKER_SECRET").ok()
        } else {
            __v
        }
    })
    .is_some()
}

// UNIMPLEMENTED: return type of `_proxy_activity_hls_to_worker` cannot be determined uniquely from its return statements (keep_alive.py:63:0)

// UNIMPLEMENTED: decorator `@app.route("/")` is unsupported by default (keep_alive.py:128:0)
pub fn home() -> String {
    "alive".to_string()
}

// UNIMPLEMENTED: function `configure_coder` has unannotated parameter(s): bot (keep_alive.py:132:0)

pub fn _authorized(expected_path: String) -> bool {
    if request.method != "POST" || request.path != expected_path {
        return false;
    }
    let mut secret =
        std::env::var(&"CODER_SERVICE_SHARED_SECRET").unwrap_or_else(|_| "".to_string());
    let mut timestamp = request.headers.get("X-AGO-Coder-Timestamp", "");
    let mut nonce = request.headers.get("X-AGO-Coder-Nonce", "");
    let mut signature = request.headers.get("X-AGO-Coder-Signature", "");
    if !(!(secret).is_empty())
        || !(timestamp)
        || !((__XlatePattern::new(&"[0-9a-f]{48}").fullmatch(&nonce)).is_some())
        || !(signature)
    {
        return false;
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (signed_at) escape into enclosing scope (keep_alive.py:146:4)
    if (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        - signed_at)
        .abs()
        > _SIGNATURE_TTL_SECONDS
    {
        return false;
    }
    let mut body_hash = hashlib.sha256(request.get_data()).hexdigest();
    let mut signed_payload = format!(
        "POST\n{}\n{}\n{}\n{}",
        expected_path, timestamp, nonce, body_hash
    )
    .as_bytes()
    .to_vec();
    let mut expected = hmac
        .new(secret.as_bytes().to_vec(), signed_payload, hashlib.sha256)
        .hexdigest();
    if !(secrets.compare_digest(signature, expected)) {
        return false;
    }
    // UNIMPLEMENTED: statement Global is not supported in v1 (keep_alive.py:159:4)
    let mut now = __xlate_monotonic();
    // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:161:4)
    true
}

pub fn _within_rate_limit(user_id: String) -> bool {
    let mut now = __xlate_monotonic();
    let mut requests = _recent_requests[user_id];
    while requests && now - requests[0 as usize] >= (_WINDOW_SECONDS as f64) {
        requests.popleft();
    }
    if ((requests).len() as i64) >= _MAX_REQUESTS_PER_WINDOW {
        return false;
    }
    requests.append(now);
    true
}

pub fn _within_activity_rate_limit(user_id: String, guild_id: String, channel_id: String) -> bool {
    let mut now = __xlate_monotonic();
    let mut key = (user_id, guild_id, channel_id);
    // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:188:4)
    true
}

// UNIMPLEMENTED: function _fetch_activity_music_snapshot: return type annotation has no Rust equivalent in v1 (keep_alive.py:198:0)

// UNIMPLEMENTED: class _HlsFailed: inheritance from RuntimeError is not supported in v1 (keep_alive.py:229:0)

// UNIMPLEMENTED: function `_pick_video_source` has unannotated parameter(s): info (keep_alive.py:233:0)

pub fn _run_ffmpeg_task(video_id: String, directory: &PathBuf, manifest: &PathBuf) {
    // UNIMPLEMENTED: annotated assignment `process` has an unsupported type annotation (keep_alive.py:252:4)
    // UNIMPLEMENTED: annotated assignment `stderr_tail` has an unsupported type annotation (keep_alive.py:253:4)
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<()> {
                let mut options = serde_json::json!({ "format": "bestvideo[height<=720]/best[height<=720]/best", "noplaylist": true, "quiet": true, "no_warnings": true, "socket_timeout": 10 });
                // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:265:8)
                let (mut stream_url, mut headers) = _pick_video_source(info);
                let mut header_value = headers
                    .items()
                    .into_iter()
                    .filter_map(|__comp_item| {
                        let (key, value) = __comp_item.clone();
                        Some(format!("{}: {}\r\n", key, value))
                    })
                    .join("");
                let mut command = vec![
                    "ffmpeg".to_string(),
                    "-hide_banner".to_string(),
                    "-loglevel".to_string(),
                    "error".to_string(),
                ];
                if !(header_value).is_empty() {
                    command += vec!["-headers".to_string(), header_value];
                }
                command += vec![
                    "-re".to_string(),
                    "-i".to_string(),
                    stream_url,
                    "-map".to_string(),
                    "0:v:0".to_string(),
                    "-an".to_string(),
                    "-c:v".to_string(),
                    "libx264".to_string(),
                    "-preset".to_string(),
                    "ultrafast".to_string(),
                    "-tune".to_string(),
                    "zerolatency".to_string(),
                    "-r".to_string(),
                    "24".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                    "-g".to_string(),
                    "48".to_string(),
                    "-keyint_min".to_string(),
                    "48".to_string(),
                    "-sc_threshold".to_string(),
                    "0".to_string(),
                    "-force_key_frames".to_string(),
                    "expr:gte(t,n_forced*2)".to_string(),
                    "-f".to_string(),
                    "hls".to_string(),
                    "-hls_time".to_string(),
                    "2".to_string(),
                    "-hls_list_size".to_string(),
                    "0".to_string(),
                    "-hls_flags".to_string(),
                    "independent_segments".to_string(),
                    "-hls_segment_filename".to_string(),
                    __truediv((directory as f64), ("seg-%06d.ts" as f64))
                        .to_string_lossy()
                        .into_owned(),
                    manifest.to_string_lossy().into_owned(),
                ];
                let mut process = subprocess.Popen(command);
                // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:295:8)
                // UNIMPLEMENTED: function `read_ffmpeg_errors` has unannotated parameter(s): proc (keep_alive.py:298:8)
                Thread().start();
                let mut deadline = __xlate_monotonic() + (_HLS_MANIFEST_WAIT_SECONDS as f64);
                while !(manifest.exists())
                    && process.poll().is_none()
                    && __xlate_monotonic() < deadline
                {
                    __xlate_time_sleep(0.25);
                }
                if !(manifest.exists()) {
                    if process.poll().is_none() {
                        process.terminate();
                        __xlate_raise(
                            "RuntimeError",
                            format!("{}", "FFmpeg did not create an HLS manifest in time"),
                        );
                    }
                    __xlate_time_sleep(0.2);
                    let mut reason = {
                        let __v = (stderr_tail.join(" / ")).clone();
                        if !__v.is_empty() {
                            __v
                        } else {
                            format!("exit code {}", process.returncode)
                        }
                    };
                    __xlate_raise(
                        "RuntimeError",
                        format!(
                            "{}",
                            format!("FFmpeg exited before creating a manifest: {}", reason)
                        ),
                    );
                }
                // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:321:8)
                None
            },
        ));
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
                                let e: String = __exc.msg.clone();
                                let mut detail = __xlate_slice_str(
                                    &format!("{}", e),
                                    None,
                                    Some(400 as i64),
                                    None,
                                );
                                logger.error("[ActivityVideo] HLS background task failed video_id=%s error=%s", video_id, detail);
                                if process.is_some() && process.poll().is_none() {
                                    process.terminate();
                                }
                                // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:329:8)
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
}

pub fn _prepare_activity_hls(video_id: String) -> Option<PathBuf> {
    _HLS_CACHE_DIR.mkdir();
    let mut directory = __truediv((_HLS_CACHE_DIR as f64), (video_id as f64));
    // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:340:4)
}

// UNIMPLEMENTED: decorator `@app.post("/internal/coder/run")` is unsupported by default (keep_alive.py:386:0)
// UNIMPLEMENTED: return type of `run_coder` cannot be determined uniquely from its return statements (keep_alive.py:386:0)

// UNIMPLEMENTED: decorator `@app.post("/internal/activity/music-state")` is unsupported by default (keep_alive.py:417:0)
// UNIMPLEMENTED: return type of `activity_music_state` cannot be determined uniquely from its return statements (keep_alive.py:417:0)

// UNIMPLEMENTED: decorator `@app.post("/internal/activity/music-video")` is unsupported by default (keep_alive.py:454:0)
// UNIMPLEMENTED: return type of `activity_music_video` cannot be determined uniquely from its return statements (keep_alive.py:454:0)

pub fn _hls_cleanup_worker() {
    while true {
        __xlate_time_sleep(60.0);
        let mut now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        // UNIMPLEMENTED: `with` context manager is unsupported (keep_alive.py:538:8)
        if _HLS_CACHE_DIR.exists() {
            for d in _HLS_CACHE_DIR.iterdir() {
                if d.is_dir() {
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_5: Option<()> = None;
                        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                if now - d.stat().st_mtime > _HLS_CACHE_TTL_SECONDS {
                                    shutil.rmtree(d);
                                }
                                None
                            },
                        ));
                        match __try_res_4 {
                            Ok(__r) => {
                                if __r.is_some() {
                                    __try_ret_5 = __r;
                                } else {
                                }
                            }
                            Err(__payload) => {
                                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                    let __exc = __exc.clone();
                                    if __xlate_exc_matches(&__exc, "Exception") {
                                        let __h_res_7 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<()> { None }),
                                        );
                                        match __h_res_7 {
                                            Ok(__hr) => {
                                                __try_ret_5 = __hr;
                                            }
                                            Err(__hp) => {
                                                __try_pend_6 = Some(__hp);
                                            }
                                        }
                                    } else {
                                        __try_pend_6 = Some(__payload);
                                    }
                                } else {
                                    __try_pend_6 = Some(__payload);
                                }
                            }
                        }
                        if let Some(__p) = __try_pend_6 {
                            std::panic::resume_unwind(__p);
                        }
                        if let Some(__v) = __try_ret_5 {
                            return;
                        }
                    }
                }
            }
        }
    }
}

pub fn run() {
    Thread().start();
    app.run();
}

pub fn keep_alive() {
    Thread().start();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut app = Flask("");
        // UNIMPLEMENTED: assignment target is unsupported (keep_alive.py:28:0)
        let mut logger = __XlateLogger::new("keep_alive");
        // UNIMPLEMENTED: annotated assignment `_bot` has an unsupported type annotation (keep_alive.py:31:0)
        // UNIMPLEMENTED: annotated assignment `_recent_requests` has an unsupported type annotation (keep_alive.py:32:0)
        // UNIMPLEMENTED: annotated assignment `_activity_requests` has an unsupported type annotation (keep_alive.py:33:0)
        let mut _nonce_lock = __XlateLock::new();
        let mut _activity_rate_lock = __XlateLock::new();
        let mut _video_lock = __XlateLock::new();
        let mut _video_locks: HashMap<String, Lock> = defaultdict(Lock);
        // UNIMPLEMENTED: annotated assignment `_hls_processes` has an unsupported type annotation (keep_alive.py:41:0)
        let mut _HLS_CACHE_TTL_SECONDS = 15 * 60;
        let mut _HLS_CACHE_DIR = std::path::PathBuf::from(
            std::env::var(&"ACTIVITY_VIDEO_CACHE_DIR").unwrap_or_else(|_| {
                std::env::temp_dir()
                    .to_string_lossy()
                    .into_owned()
                    .to_string()
            }),
        )
        .join("agobot-activity-hls");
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
