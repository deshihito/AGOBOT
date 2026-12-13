//! AI TRPG の GM 層（DeepAI Code 経由、free-only は既存ルートが担保）。
//!
//! GM は構造化 JSON だけを返し、状態変更は提案に留まる（適用は
//! session.apply_deltas のホワイトリスト検証を通る）。AI が使えない・
//! 壊れた JSON を返した場合は、パック同梱の公式台本と定型解決で
//! セッションが止まらないようにする（フォールバック）。
//! 秘密情報（NPC の secret、未開示の手がかり）は、開示条件を満たすまで
//! GM への文脈にも含めない。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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
fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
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

// import json (mapped)

// import logging (mapped)

// import re (mapped)

pub use crate::core::game::trpg::packs::get_pack;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.trpg.gm"))
}

pub const _PREFERRED_MODEL_HINT: &str = "claude-haiku";

pub const _MAX_NARRATION: i64 = 1200;

pub async fn _pick_model() -> Option<String> {
    let mut models: Vec<Value> = Vec::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<String>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = __xlate_catch_future((async || -> Option<Option<String>> {
            // project import `core.general.ai` resolved via crate::
            models = (crate::core::general::ai::ai_deepai_code::fetch_models()).await;
            None
        })())
        .await;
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
                            || -> Option<Option<String>> {
                                __data_logger().debug(&format!(
                                    "{}",
                                    "TRPG GM: モデル一覧の取得に失敗しました"
                                ));
                                return Some({ None });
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
    let mut ids = models
        .iter()
        .filter(|m| __truthy(&(__get(&(**m), "id"))))
        .map(|m| {
            __str_of(&{
                let __v = (__get(&(*m), "id")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                }
            })
        })
        .collect::<Vec<_>>();
    for model_id in ids {
        if model_id.contains(_PREFERRED_MODEL_HINT) {
            return Some(model_id);
        }
    }
    if !(ids).is_empty() {
        Some(__xlate_index(&ids, 0 as i64))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub async fn _chat(messages: Vec<Value>, max_tokens: i64) -> Option<String> {
    let mut model = (_pick_model()).await;
    if !((model).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return { None };
    }
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Option<String>> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 = __xlate_catch_future((async || -> Option<Option<String>> {
            // project import `core.general.ai` resolved via crate::
            return Some(Some(
                (crate::core::general::ai::ai_deepai_code::chat(
                    model.clone().unwrap(),
                    messages,
                    max_tokens,
                    { None },
                ))
                .await,
            ));
            None
        })())
        .await;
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
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<String>> {
                                __data_logger().info(&format!("{}", "TRPG GM: DeepAI Code の呼び出しに失敗したため定型解決に落とします"));
                                return Some({ None });
                                None
                            },
                        ));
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
            return __v;
        }
    }
    unreachable!();
}

pub fn parse_gm_json(text: Option<String>) -> Option<Value> {
    if !((text).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return { None };
    }
    let mut stripped = __XlatePattern::new(&"```(?:json)?").sub(&"", &text.clone().unwrap());
    let mut start = __xlate_str_find(&stripped, &"{");
    let mut end = __xlate_str_rfind(&stripped, &"}");
    if start < 0 || end <= start {
        return { None };
    }
    let mut data: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<Option<Value>> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                data = serde_json::from_str::<serde_json::Value>(&__xlate_slice_str(
                    &stripped,
                    Some(start as i64),
                    Some(end + 1 as i64),
                    None,
                ))
                .unwrap();
                None
            }));
        match __try_res_8 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_9 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                        let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_11 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                } else {
                    __try_pend_10 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_10 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_9 {
            return __v;
        }
    }
    if (data.is_object()) {
        Some(data)
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn _scenario_context(pack: &Value, include_secrets: bool) -> Value {
    let mut scenario = (pack)
        .get("scenario")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "scenario")))
        .clone();
    let mut data = serde_json::Value::Object(
        vec![
            (
                ("title").to_string(),
                ((scenario)
                    .get("title")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "title")))
                    .clone())
                .clone(),
            ),
            (
                ("premise").to_string(),
                ((scenario)
                    .get("premise")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "premise")))
                    .clone())
                .clone(),
            ),
            (
                ("handout").to_string(),
                ((scenario)
                    .get("handout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "handout")))
                    .clone())
                .clone(),
            ),
            (
                ("locations").to_string(),
                ((scenario)
                    .get("locations")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "locations")))
                    .clone())
                .clone(),
            ),
            (
                ("npcs").to_string(),
                serde_json::to_value(
                    &({
                        let __v = ((scenario)
                            .get("npcs")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "npcs")))
                            .clone());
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
                    .map(|npc| {
                        let mut __d = ({
                            let __t = ((
                                "name".to_string(),
                                "personality".to_string(),
                                "knows".to_string(),
                            ));
                            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
                        }
                        .map(|k| (k, __get_str(&npc, &k, "")))
                        .collect::<std::collections::HashMap<_, _>>());
                        if let (Some(__o), Some(__r)) = (
                            __d.as_object_mut(),
                            (if include_secrets {
                                serde_json::Value::Object(
                                    vec![(
                                        ("secret").to_string(),
                                        serde_json::to_value(&(__get_str(&npc, "secret", "")))
                                            .unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                )
                            } else {
                                serde_json::Value::Object(vec![].into_iter().collect())
                            })
                            .as_object(),
                        ) {
                            for (__k, __v) in __r {
                                __o.insert(__k.clone(), __v.clone());
                            }
                        }
                        __d
                    })
                    .collect::<Vec<_>>()),
                )
                .unwrap(),
            ),
            (
                ("endings").to_string(),
                ((scenario)
                    .get("endings")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "endings")))
                    .clone())
                .clone(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    data
}

pub async fn generate_scenario(pack: &Value) -> Value {
    let mut prompt = format!("あなたは TRPG のシナリオ作者です。テーマ「{}」（{}）で、Discord で60〜90分で遊べる短編シナリオの台本を JSON だけで作ってください。キーは title, premise, handout, locations(3〜5件), npcs([{{name, personality, knows, secret}}]), clues([{{id, text, gate}}]), endings(2件) です。手がかりは2〜3件、秘密は npcs と clues の gate の裏に置き、プレイヤーが知る前提情報は handout にだけ書いてください。", __str_of(&(pack).get("name").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name"))).clone()), __str_of(&(pack).get("tone").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "tone"))).clone()));
    let mut text = (_chat(
        vec![serde_json::Value::Object(
            vec![
                (
                    ("role").to_string(),
                    serde_json::to_value(&("user")).unwrap(),
                ),
                (
                    ("content").to_string(),
                    serde_json::to_value(&(prompt)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )],
        2000,
    ))
    .await;
    let mut data = parse_gm_json(text);
    if ({
        let __v = (data).clone();
        if (__v).as_ref().is_some_and(|__x| __truthy(__x)) {
            Some(
                serde_json::to_value(
                    &({
                        let __t = ((
                            "title".to_string(),
                            "premise".to_string(),
                            "locations".to_string(),
                            "npcs".to_string(),
                            "endings".to_string(),
                        ));
                        vec![
                            __t.0.clone(),
                            __t.1.clone(),
                            __t.2.clone(),
                            __t.3.clone(),
                            __t.4.clone(),
                        ]
                        .into_iter()
                    }
                    .all(|key| data.get(&(*key)).is_some())),
                )
                .unwrap(),
            )
        } else {
            __v
        }
    })
    .as_ref()
    .is_some_and(|__x| __truthy(__x))
    {
        (data.as_mut().unwrap())
            .as_object_mut()
            .unwrap()
            .entry(("handout").to_string())
            .or_insert(serde_json::to_value(&("")).unwrap())
            .clone();
        (data.as_mut().unwrap())
            .as_object_mut()
            .unwrap()
            .entry(("clues").to_string())
            .or_insert(serde_json::Value::Array(vec![]))
            .clone();
        return data.clone().unwrap();
    }
    (pack)
        .get("scenario")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "scenario")))
        .clone()
}

// UNIMPLEMENTED: function `build_resolve_messages` has unannotated parameter(s): session (core/game/trpg/gm.py:113:0)

// UNIMPLEMENTED: function `fallback_resolution` has unannotated parameter(s): session (core/game/trpg/gm.py:165:0)

// UNIMPLEMENTED: function `resolve_turn` has unannotated parameter(s): session (core/game/trpg/gm.py:182:0)

fn main() {}
