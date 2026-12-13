//! Small, read-only projection of Music state for the Discord Activity.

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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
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
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

// import math (mapped)

// import re (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/vc/music/music_activity.py:7:0)

pub fn __data__VIDEO_ID() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^[A-Za-z0-9_-]{11}$"))
}

pub fn extract_youtube_video_id(url: &Value) -> Option<String> {
    if !(url.is_string()) || ((url.as_str().unwrap().to_string()).chars().count() as i64) > 2048 {
        return { None };
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (host, parsed) escape into enclosing scope (core/vc/music/music_activity.py:16:4)
    let mut candidate = ();
    if host == "youtu.be" {
        candidate = parsed.path.strip("/").split("/", 1)[0 as usize];
    } else if host == "youtube.com" || host.endswith(".youtube.com") {
        let mut query_id = parse_qs(parsed.query).get("v", vec![()])[0 as usize];
        if query_id {
            candidate = query_id;
        } else {
            let mut parts = parsed
                .path
                .split("/")
                .into_iter()
                .filter(|part| part)
                .map(|part| part)
                .collect::<Vec<_>>();
            if ((parts).len() as i64) >= 2
                && std::collections::HashSet::from([
                    "embed".to_string(),
                    "shorts".to_string(),
                    "live".to_string(),
                    "v".to_string(),
                ])
                .contains(&parts[0 as usize])
            {
                candidate = parts[1 as usize];
            }
        }
    } else if host == "youtube-nocookie.com" || host.endswith(".youtube-nocookie.com") {
        let mut parts = parsed
            .path
            .split("/")
            .into_iter()
            .filter(|part| part)
            .map(|part| part)
            .collect::<Vec<_>>();
        if ((parts).len() as i64) >= 2 && parts[0 as usize] == "embed" {
            candidate = parts[1 as usize];
        }
    }
    {
        let _ = (if {
            let __v = ({
                let _ = &candidate;
                false
            })
            .clone();
            if __v {
                __data__VIDEO_ID().fullmatch(&candidate)
            } else {
                __v
            }
        } {
            {
                let _ = (candidate);
                None
            }
        } else {
            {
                let _ = (());
                None
            }
        });
        None
    }
}

pub fn _finite_number(value: &Value, fallback: f64) -> f64 {
    let mut result: f64 = 0.0f64;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<f64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<f64> {
                result = (value as f64);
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError|OverflowError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<f64> {
                                return Some(fallback);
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
    if (result as f64).is_finite() {
        result
    } else {
        fallback
    }
}

pub fn build_music_activity_snapshot(state: &Value, is_playing: bool, now: Option<f64>) -> Value {
    let mut server_time = if now.is_none() {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
    } else {
        _finite_number(
            &(serde_json::to_value(&(now.unwrap())).unwrap()),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
        )
    };
    let mut result = serde_json::Value::Object(
        vec![
            (
                ("status").to_string(),
                serde_json::to_value(&("idle")).unwrap(),
            ),
            (
                ("serverTime").to_string(),
                serde_json::to_value(&(__xlate_round_f64(server_time, Some(3)))).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut track = __get(&state, "current_track");
    if !(track.is_array() || track.is_array()) || __len(&track) < 5 {
        return result;
    }
    let mut title = __xlate_slice_str(
        &__str_of(&{
            let __v = ((track)
                .get((1) as usize)
                .unwrap_or_else(|| {
                    __xlate_raise("IndexError", "list index out of range".to_string())
                })
                .clone())
            .clone();
            if __truthy(&(__v)) {
                __v
            } else {
                serde_json::Value::String(("").to_string())
            }
        })
        .replace(&"\r", &" ")
        .replace(&"\n", &" ")
        .trim()
        .to_string(),
        None,
        Some(200 as i64),
        None,
    );
    if (track)
        .get((4) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone()
        != true
    {
        return {
            let mut __dict_4 = serde_json::Map::new();
            match &(result) {
                serde_json::Value::Object(__dm) => {
                    for (__dk, __dv) in __dm {
                        __dict_4.insert(__dk.clone(), __dv.clone());
                    }
                }
                __other => {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' object is not a mapping",
                            match __other {
                                serde_json::Value::Null => "NoneType",
                                serde_json::Value::Bool(_) => "bool",
                                serde_json::Value::Number(__n) =>
                                    if __n.is_i64() || __n.is_u64() {
                                        "int"
                                    } else {
                                        "float"
                                    },
                                serde_json::Value::String(_) => "str",
                                serde_json::Value::Array(_) => "list",
                                serde_json::Value::Object(_) => "dict",
                            }
                        ),
                    );
                }
            }
            __dict_4.insert(
                ("status").to_string(),
                serde_json::to_value(&("unsupported")).unwrap(),
            );
            __dict_4.insert(
                ("title").to_string(),
                serde_json::to_value(&(title)).unwrap(),
            );
            serde_json::Value::Object(__dict_4)
        };
    }
    let mut video_id = extract_youtube_video_id(__get(&state, "current_yt_page_url"));
    if video_id.is_none() {
        return {
            let mut __dict_5 = serde_json::Map::new();
            match &(result) {
                serde_json::Value::Object(__dm) => {
                    for (__dk, __dv) in __dm {
                        __dict_5.insert(__dk.clone(), __dv.clone());
                    }
                }
                __other => {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' object is not a mapping",
                            match __other {
                                serde_json::Value::Null => "NoneType",
                                serde_json::Value::Bool(_) => "bool",
                                serde_json::Value::Number(__n) =>
                                    if __n.is_i64() || __n.is_u64() {
                                        "int"
                                    } else {
                                        "float"
                                    },
                                serde_json::Value::String(_) => "str",
                                serde_json::Value::Array(_) => "list",
                                serde_json::Value::Object(_) => "dict",
                            }
                        ),
                    );
                }
            }
            __dict_5.insert(
                ("status").to_string(),
                serde_json::to_value(&("unsupported")).unwrap(),
            );
            __dict_5.insert(
                ("title").to_string(),
                serde_json::to_value(&(title)).unwrap(),
            );
            serde_json::Value::Object(__dict_5)
        };
    }
    let mut speed = _finite_number(
        &(__get_or(&state, "speed", serde_json::to_value(&(1.0)).unwrap())),
        1.0,
    );
    if speed < 0.25 || speed > 4.0 {
        speed = 1.0;
    }
    let mut position = (0.0).max(_finite_number(
        &(__get_or(
            &state,
            "elapsed_offset",
            serde_json::to_value(&(0.0)).unwrap(),
        )),
        0.0,
    ));
    let mut paused = __truthy(&(__get(&state, "is_paused")));
    let mut status = if paused {
        "paused"
    } else {
        if is_playing {
            "playing"
        } else {
            "loading"
        }
    };
    if status == "playing" {
        let mut started_at = _finite_number(
            &(__get_or(
                &state,
                "start_time",
                serde_json::to_value(&(server_time)).unwrap(),
            )),
            server_time,
        );
        if started_at > 0.0 {
            position += (0.0).max(server_time - started_at) * speed;
        }
    }
    let mut duration = (0.0).max(_finite_number(
        &((track)
            .get((2) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone()),
        0.0,
    ));
    if duration > 0.0 {
        position = (position).min(duration);
    }
    {
        let __src = serde_json::Value::Object(
            vec![
                (
                    ("status").to_string(),
                    serde_json::to_value(&(status)).unwrap(),
                ),
                (
                    ("videoId").to_string(),
                    serde_json::to_value(&(video_id.clone().unwrap())).unwrap(),
                ),
                (
                    ("title").to_string(),
                    serde_json::to_value(&(title)).unwrap(),
                ),
                (
                    ("positionSeconds").to_string(),
                    serde_json::to_value(&(__xlate_round_f64(position, Some(3)))).unwrap(),
                ),
                (
                    ("durationSeconds").to_string(),
                    serde_json::to_value(&(__xlate_round_f64(duration, Some(3)))).unwrap(),
                ),
                (
                    ("playbackRate").to_string(),
                    serde_json::to_value(&(__xlate_round_f64(speed, Some(3)))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        if let Some(__o) = __src.as_object() {
            for (__k, __v) in __o {
                (result)
                    .as_object_mut()
                    .unwrap()
                    .insert(__k.clone(), __v.clone());
            }
        }
    };
    result
}

fn main() {}
