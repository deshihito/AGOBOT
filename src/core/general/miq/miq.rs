//! MIQ（引用画像）の中核：フォント解決・絵文字フォールバック・基本描画・設定保存。元 cogs/general.py から分割。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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
#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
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

pub use crate::core::paths::repo_root as _shared_repo_root;

pub use crate::core::support::emojis::AGO_TICKET;
pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::DICE;
pub use crate::core::support::emojis::GAME;
pub use crate::core::support::emojis::MUSIC;

pub use crate::core::general::common::*;

pub use crate::core::general::exp::levelup::_levelup_pick_font;
pub use crate::core::general::exp::levelup::_levelup_safe_name;
// UNIMPLEMENTED: project import `exp.levelup` has unresolved symbol(s): _levelup_font (core/general/miq/miq.py:9:0)

pub const MIQ_MAX_CHARS: i64 = 400;

pub const MIQ_COOLDOWN: f64 = 3.0;

pub const MIQ_GIF_MAX_FRAMES: i64 = 24;

pub const MIQ_LINE_MAX_MESSAGES: i64 = 4;

pub const MIQ_LINE_MAX_IMAGES: i64 = 2;

pub fn __data_MIQ_FORMATS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("random").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ランダム").to_string()),
                            serde_json::to_value(&(DICE)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("quote").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("引用 (従来)").to_string()),
                            serde_json::Value::String(("🖼️").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("manga").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("漫画風").to_string()),
                            serde_json::Value::String(("💥").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("音楽再生風").to_string()),
                            serde_json::to_value(&(MUSIC)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("line").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("LINE風").to_string()),
                            serde_json::Value::String(("💬").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("news").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ニュース速報風").to_string()),
                            serde_json::Value::String(("📺").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("xpost").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("X投稿風").to_string()),
                            serde_json::Value::String(("🐦").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("rpg").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("RPG風").to_string()),
                            serde_json::to_value(&(GAME)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("blueprint").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("設計図風").to_string()),
                            serde_json::Value::String(("📐").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pixel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("レトロゲーム風").to_string()),
                            serde_json::Value::String(("👾").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("card").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("トレカ風").to_string()),
                            serde_json::Value::String(("🎴").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("neon").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ネオン風").to_string()),
                            serde_json::Value::String(("🌃").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("dark").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ダーク風").to_string()),
                            serde_json::Value::String(("🎬").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pop").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ポップ風").to_string()),
                            serde_json::Value::String(("💛").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pastel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("パステル風").to_string()),
                            serde_json::Value::String(("🌸").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("ticket").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("チケット風").to_string()),
                            serde_json::to_value(&(AGO_TICKET)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("note").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ノート風").to_string()),
                            serde_json::Value::String(("📓").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pair").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ペアハート風").to_string()),
                            serde_json::Value::String(("💞").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("versus").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("VS対決風").to_string()),
                            serde_json::Value::String(("⚔️").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ゴールド縦書き風").to_string()),
                            serde_json::Value::String(("👑").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("tate").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("和風縦書き風").to_string()),
                            serde_json::Value::String(("🎋").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("novel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("小説風").to_string()),
                            serde_json::to_value(&(BOOK)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("glass").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("グラスカード風").to_string()),
                            serde_json::Value::String(("💠").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const MIQ_RANDOM_POOL: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "quote",
    "manga",
    "music",
    "news",
    "xpost",
    "rpg",
    "blueprint",
    "pixel",
    "card",
    "neon",
    "dark",
    "pop",
    "pastel",
    "ticket",
    "note",
    "luxury",
    "tate",
    "novel",
    "glass",
);

// UNIMPLEMENTED: function `miq_resolve_format` has unannotated parameter(s): prefs_or_format (core/general/miq/miq.py:59:0)

pub fn _miq_repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn __data__MIQ_ASSET_FONTS() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _MIQ_REPO_ROOT.join("assets").join("fonts"))
}

pub fn _miq_af(name: String) -> String {
    __data__MIQ_ASSET_FONTS()
        .join(&name)
        .to_string_lossy()
        .into_owned()
}

pub fn __data__MIQ_REPO_FONT() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        _MIQ_REPO_ROOT
            .join("font.ttf")
            .to_string_lossy()
            .into_owned()
    })
}

pub const MIQ_THEMES: &[(&str, (&str, &str, (i64, i64, i64), (i64, i64, i64)))] = &[
    (
        "bw",
        ("Black/White (default)", "🖤", (0, 0, 0), (255, 255, 255)),
    ),
    ("wb", ("White/Black", "🤍", (255, 255, 255), (0, 0, 0))),
    ("navy", ("Navy/Ice", "💙", (9, 16, 38), (214, 232, 255))),
    ("rose", ("Wine/Rose", "❤️", (46, 8, 20), (255, 224, 232))),
    (
        "forest",
        ("Forest/Mint", "💚", (8, 30, 22), (212, 255, 232)),
    ),
    (
        "sepia",
        ("Paper/Brown", "🤎", (244, 235, 214), (62, 42, 22)),
    ),
];

pub fn __global__MIQ_FONTS_CACHE(
) -> &'static std::sync::Mutex<Option<Vec<(String, String, Option<String>)>>> {
    static DATA: std::sync::OnceLock<
        std::sync::Mutex<Option<Vec<(String, String, Option<String>)>>>,
    > = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub const _MIQ_JP_PROBE: &str = "あア漢字かなカナ、。ー";

pub fn _font_covers_japanese(path: String) -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<bool> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: import `fontTools.ttLib` has no Rust mapping (core/general/miq/miq.py:162:8)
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
                            || -> Option<bool> {
                                return Some(true);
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
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<bool> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (cmap) escape into enclosing scope (core/general/miq/miq.py:166:8)
                return Some(
                    _MIQ_JP_PROBE
                        .chars()
                        .map(|__c| __c.to_string())
                        .all(|ch| cmap.contains(&__xlate_ord(&*ch))),
                );
                None
            }));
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
                            || -> Option<bool> {
                                return Some(false);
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

pub fn _miq_discover_asset_fonts() -> Vec<(String, String, String)> {
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq.py:186:4)
    if !(__data__MIQ_ASSET_FONTS().is_dir()) {
        return vec![];
    }
    let mut discovered: Vec<(String, String, String)> = vec![];
    for entry in {
        let mut __v = std::fs::read_dir(&__data__MIQ_ASSET_FONTS())
            .unwrap_or_else(|__e| __xlate_raise("OSError", __e.to_string()))
            .filter_map(|__e| __e.ok().map(|__e| __e.path()))
            .collect::<Vec<std::path::PathBuf>>()
            .clone();
        let __kf = |p| p.name.lower();
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    } {
        if !(entry.is_file())
            || !(".ttf".to_string(), ".otf".to_string(), ".ttc".to_string()).contains(
                &entry
                    .extension()
                    .map(|__s| format!(".{}", __s.to_string_lossy()))
                    .unwrap_or_default()
                    .to_lowercase(),
            )
        {
            continue;
        }
        let mut path = entry.to_string_lossy().into_owned();
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/miq/miq.py:195:8)
        if !(_font_covers_japanese(path)) {
            continue;
        }
        let mut key = {
            let __v = ({
                let __chars = "_";
                __XlatePattern::new(&"[^a-z0-9]+")
                    .sub(
                        &"_",
                        &entry
                            .file_stem()
                            .map(|__s| __s.to_string_lossy().into_owned())
                            .unwrap_or_default()
                            .to_lowercase(),
                    )
                    .trim_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            })
            .clone();
            if !__v.is_empty() {
                __v
            } else {
                "asset".to_string()
            }
        };
        discovered.push((
            key,
            entry
                .file_stem()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path,
        ));
    }
    discovered
}

pub fn _miq_available_fonts() -> Vec<(String, String, Option<String>)> {
    if __global__MIQ_FONTS_CACHE()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return (__global__MIQ_FONTS_CACHE().lock().unwrap().clone()).unwrap();
    }
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq.py:218:4)
    let mut found: Vec<(String, String, Option<String>)> = vec![];
    for (key, label, paths) in _MIQ_FONT_DEFS {
        for path in paths {
            if !(path) || !(std::path::Path::new(&path).exists()) {
                continue;
            }
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/miq/miq.py:225:12)
            if !(_font_covers_japanese(path)) {
                continue;
            }
            found.push((key, label, path));
            break;
        }
    }
    let mut _seen_paths = found
        .iter()
        .filter_map(|__comp_item| {
            let (_k, _l, path) = __comp_item.clone();
            if (path).is_some() {
                Some(path)
            } else {
                None
            }
        })
        .collect::<std::collections::HashSet<_>>();
    let mut _seen_keys = found
        .iter()
        .filter_map(|__comp_item| {
            let (key, _l, _p) = __comp_item.clone();
            Some(key)
        })
        .collect::<std::collections::HashSet<_>>();
    for (key, label, path) in _miq_discover_asset_fonts() {
        if _seen_paths.contains(&path) || _seen_keys.contains(&key) {
            continue;
        }
        found.push({
            let __t = ((key, label, path));
            (__t.0, __t.1, Some(__t.2))
        });
        _seen_paths.add(path);
        _seen_keys.add(key);
    }
    if !(!(found).is_empty()) {
        let mut repo = __data__MIQ_REPO_FONT();
        if __truthy(
            &({
                let __v = (repo).clone();
                if !__v.is_empty() {
                    serde_json::to_value(&(std::path::Path::new(&repo).exists())).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<Vec<(String, String, Option<String>)>> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<(String, String, Option<String>)>> {
                        ImageFont.truetype(repo, 20);
                        if _font_covers_japanese(repo) {
                            found.push({
                                let __t = ((
                                    "hachi".to_string(),
                                    ("Hachi Maru Pop (リポジトリ同梱)").to_string(),
                                    repo,
                                ));
                                (__t.0, __t.1, Some(__t.2))
                            });
                        }
                        None
                    },
                ));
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_11 =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                        || -> Option<Vec<(String, String, Option<String>)>> {
                                            logger.debug(&format!(
                                                "{}",
                                                "MIQ: フォント情報の読み込みに失敗しました"
                                            ));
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
        }
    }
    if !(!(found).is_empty()) {
        found.push((
            "default".to_string(),
            "Default".to_string(),
            (_levelup_pick_font()).0,
        ));
    }
    *__global__MIQ_FONTS_CACHE().lock().unwrap() = Some(found);
    found
}

// UNIMPLEMENTED: return type of `_miq_load_font` cannot be determined uniquely from its return statements (core/general/miq/miq.py:261:0)

pub const _MIQ_EMOJI_SIZE: i64 = 109;

pub const _MIQ_EMOJI_PATHS: (&str, &str, &str, &str) = (
    "assets/fonts/NotoColorEmoji.ttf",
    "assets/fonts/emoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji-Regular.ttf",
);

pub const _MIQ_SYMBOL_PATHS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
);

pub fn __global__MIQ_EMOJI_PATH_CACHE() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_emoji_font_path() -> Option<String> {
    if __global__MIQ_EMOJI_PATH_CACHE()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return {
            let _ = (__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap().clone());
            None
        };
    }
    *__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap() = "";
    let mut root = _MIQ_REPO_ROOT;
    for cand in {
        let __t = (_MIQ_EMOJI_PATHS);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        let mut p = if !(cand.starts_with(&"/")) {
            root.join(cand).to_string_lossy().into_owned()
        } else {
            cand.to_string()
        };
        if std::path::Path::new(&p).exists() {
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/miq/miq.py:304:12)
        }
    }
    {
        let _ = ({
            let __v = (__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap().clone()).clone();
            if false {
                __v
            } else {
                ()
            }
        });
        None
    }
}

pub fn _miq_font_cmap(path: String) -> Option<Value> {
    if _MIQ_FONT_CMAP_CACHE.get(&path).is_some() {
        return Some(
            (_MIQ_FONT_CMAP_CACHE)
                .get(path.as_str())
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", path.as_str())))
                .clone(),
        );
    }
    let mut cmap = ();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_13: Option<Option<Value>> = None;
        let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_12 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                // UNIMPLEMENTED: import `fontTools.ttLib` has no Rust mapping (core/general/miq/miq.py:321:8)
                cmap = TTFont(path).getBestCmap();
                None
            }));
        match __try_res_12 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_13 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_15 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                logger.debug(&format!(
                                    "{}",
                                    "MIQ: フォントの cmap 取得に失敗しました"
                                ));
                                cmap = ();
                                None
                            },
                        ));
                        match __h_res_15 {
                            Ok(__hr) => {
                                __try_ret_13 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_14 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_14 = Some(__payload);
                    }
                } else {
                    __try_pend_14 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_14 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_13 {
            return __v;
        }
    }
    _MIQ_FONT_CMAP_CACHE[path] = serde_json::to_value(&(cmap)).unwrap();
    {
        let _ = (cmap);
        None
    }
}

pub fn _miq_font_has_char(path: String, ch: String) -> bool {
    let mut cmap = _miq_font_cmap(path);
    if cmap.is_none() {
        return true;
    }
    cmap.contains(&__xlate_ord(&ch))
}

pub fn _miq_split_units(text: String) -> Vec<String> {
    let mut units: Vec<String> = vec![];
    let mut i = 0;
    let mut n = ((text).chars().count() as i64);
    while i < n {
        let mut unit = __xlate_str_index(&text, i as i64);
        i += 1;
        while i < n {
            let mut o = __xlate_ord(&__xlate_str_index(&text, i as i64));
            if (65039, 65038).contains(&o) || {
                let __cmp_16 = o;
                (127995 <= __cmp_16) && (__cmp_16 <= 127999)
            } {
                unit.push_str(&__xlate_str_index(&text, i as i64));
                i += 1;
                continue;
            }
            if o == 8205 && i + 1 < n {
                unit.push_str(&format!(
                    "{}{}",
                    __xlate_str_index(&text, i as i64),
                    __xlate_str_index(&text, i + 1 as i64)
                ));
                i += 2;
                continue;
            }
            if o == 8419 {
                unit.push_str(&__xlate_str_index(&text, i as i64));
                i += 1;
                break;
            }
            break;
        }
        units.push(unit.clone());
    }
    units
}

pub fn _miq_unit_bases(unit: String) -> String {
    unit.chars()
        .map(|__c| __c.to_string())
        .filter(|ch| {
            !(65039, 65038, 8205, 8419).contains(&__xlate_ord(&ch))
                && !({
                    let __cmp_17 = __xlate_ord(&ch);
                    (127995 <= __cmp_17) && (__cmp_17 <= 127999)
                })
        })
        .map(|ch| ch)
        .join("")
}

pub fn _miq_is_emoji_unit(unit: String, emoji_path: Option<String>) -> bool {
    if !((emoji_path).is_some()) {
        return false;
    }
    let mut bases = _miq_unit_bases(unit);
    if !(!(bases).is_empty()) {
        return false;
    }
    let mut o = __xlate_ord(&__xlate_str_index(&bases, 0 as i64));
    if o < 8192 && !"©®".contains(&__xlate_str_index(&bases, 0 as i64)) {
        return false;
    }
    _miq_font_has_char((emoji_path).unwrap(), __xlate_str_index(&bases, 0 as i64))
}

pub fn _miq_fallback_fonts(primary_path: Option<String>, size: i64) -> Vec<String> {
    let mut chain = vec![];
    // UNIMPLEMENTED: annotated assignment `seen` has an unsupported type annotation (core/general/miq/miq.py:390:4)
    // UNIMPLEMENTED: function `_add` has unannotated parameter(s): path (core/general/miq/miq.py:392:4)
    _add(primary_path);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_19: Option<Vec<String>> = None;
        let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_18 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                for (_k, _l, path) in _miq_available_fonts() {
                    _add(path);
                }
                None
            }));
        match __try_res_18 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_19 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_21 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<String>> {
                                logger.debug(&format!(
                                    "{}",
                                    "MIQ: フォールバックフォントの収集に失敗しました"
                                ));
                                None
                            },
                        ));
                        match __h_res_21 {
                            Ok(__hr) => {
                                __try_ret_19 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_20 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_20 = Some(__payload);
                    }
                } else {
                    __try_pend_20 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_20 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_19 {
            return __v;
        }
    }
    _add(__data__MIQ_REPO_FONT());
    for cand in {
        let __t = (_MIQ_SYMBOL_PATHS);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        _add(cand);
    }
    chain
}

// UNIMPLEMENTED: function `_miq_unit_font` has unannotated parameter(s): chain (core/general/miq/miq.py:419:0)

pub fn _miq_emoji_width(unit: String, size: i64, emoji_path: String) -> f64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_23: Option<f64> = None;
        let mut __try_pend_24: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_22 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<f64> {
                // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq.py:433:8)
                let mut font = ImageFont.truetype(emoji_path, _MIQ_EMOJI_SIZE);
                let mut tmp = Image.new("RGBA", (160, 160), (0, 0, 0, 0));
                ImageDraw.Draw(tmp).text((10, 10), unit);
                let mut bbox = tmp.getbbox();
                if !(bbox) {
                    return Some((size as f64));
                }
                return Some((__truediv((size * (todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type") - todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type")) as f64), (todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type") - todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type") as f64)) as f64));
                None
            },
        ));
        match __try_res_22 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_23 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_25 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<f64> {
                                logger.debug(&format!("{}", "MIQ: 絵文字幅の計測に失敗しました"));
                                return Some((size as f64));
                                None
                            },
                        ));
                        match __h_res_25 {
                            Ok(__hr) => {
                                __try_ret_23 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_24 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_24 = Some(__payload);
                    }
                } else {
                    __try_pend_24 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_24 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_23 {
            return __v;
        }
    }
    unreachable!();
}

// UNIMPLEMENTED: function `_miq_unit_width` has unannotated parameter(s): draw, chain (core/general/miq/miq.py:447:0)

// UNIMPLEMENTED: function `_miq_render_emoji_unit` has unannotated parameter(s): layer, draw (core/general/miq/miq.py:461:0)

// UNIMPLEMENTED: function `_miq_draw_centered` has unannotated parameter(s): layer, draw, fill (core/general/miq/miq.py:485:0)

// UNIMPLEMENTED: function `_miq_wrap_units` has unannotated parameter(s): draw, text, primary_path (core/general/miq/miq.py:523:0)

// UNIMPLEMENTED: function `_miq_fit_units` has unannotated parameter(s): draw, text, primary_path (core/general/miq/miq.py:551:0)

// UNIMPLEMENTED: function `_miq_draw_units_line` has unannotated parameter(s): layer, draw, line, primary_path, fill (core/general/miq/miq.py:574:0)

// UNIMPLEMENTED: function `_miq_units_width` has unannotated parameter(s): draw, text, primary_path (core/general/miq/miq.py:595:0)

// UNIMPLEMENTED: function `_miq_truncate_units` has unannotated parameter(s): draw, text, primary_path (core/general/miq/miq.py:611:0)

// UNIMPLEMENTED: function `_miq_draw_name_units` has unannotated parameter(s): layer, draw, primary_path, fill, anchor, stroke_width (core/general/miq/miq.py:641:0)

pub fn _miq_display_text(text: Option<String>) -> String {
    if !((text).is_some()) {
        return "".to_string();
    }
    let mut out = vec![];
    for ch in text.into_iter() {
        let mut o = __xlate_ord(&ch);
        if o < 32 || o == 127 {
            out.push(" ".to_string());
        } else {
            out.push(ch);
        }
    }
    out.join("").trim().to_string()
}

pub fn __data__MIQ_CUSTOM_EMOJI() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<a?:\\w+:\\d+>"))
}

pub fn _miq_clean_text(text: Option<String>) -> String {
    text = Some(__data__MIQ_CUSTOM_EMOJI().sub(&"", &{
        let __v = (text).clone();
        if __v.is_some() {
            __v.unwrap()
        } else {
            "".to_string()
        }
    }));
    {
        __xlate_install_exc_hook();
        let mut __try_ret_27: Option<String> = None;
        let mut __try_pend_28: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_26 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                text = discord.utils.remove_markdown(text);
                None
            }));
        match __try_res_26 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_27 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_29 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                logger.debug(&format!("{}", "MIQ: マークダウン除去に失敗しました"));
                                None
                            },
                        ));
                        match __h_res_29 {
                            Ok(__hr) => {
                                __try_ret_27 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_28 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_28 = Some(__payload);
                    }
                } else {
                    __try_pend_28 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_28 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_27 {
            return __v;
        }
    }
    let mut out: Vec<String> = vec![];
    for ch in text.into_iter() {
        let mut o = __xlate_ord(&ch);
        if ch == "\n" {
            out.push(ch);
        } else if ch == "\t" || o < 32 {
            out.push((" ").to_string());
        } else if (8203, 65279).contains(&o) {
            continue;
        } else {
            out.push(ch);
        }
    }
    let mut cleaned = __XlatePattern::new(&"\\n{3,}")
        .sub(&"\n\n", &out.join(""))
        .trim()
        .to_string();
    if ((cleaned).chars().count() as i64) > MIQ_MAX_CHARS {
        cleaned = format!(
            "{}{}",
            __xlate_slice_str(&cleaned, None, Some(MIQ_MAX_CHARS - 1 as i64), None)
                .trim_end()
                .to_string(),
            "…"
        );
    }
    cleaned
}

pub fn __data__MIQ_NO_LINE_START() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        "。、，．,.!?！？」』）)］]｝}ー々ゝゞぁぃぅぇぉっゃゅょァィゥェォッャュョ…・:;：；"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<std::collections::HashSet<_>>()
    })
}

// UNIMPLEMENTED: function `_miq_wrap` has unannotated parameter(s): draw, font (core/general/miq/miq.py:733:0)

// UNIMPLEMENTED: function `_miq_fit` has unannotated parameter(s): draw (core/general/miq/miq.py:760:0)

// UNIMPLEMENTED: function `_miq_mix` has unannotated parameter(s): a, b (core/general/miq/miq.py:779:0)

// UNIMPLEMENTED: function `_miq_lum` has unannotated parameter(s): c (core/general/miq/miq.py:784:0)

// UNIMPLEMENTED: function `_miq_contrast` has unannotated parameter(s): color (core/general/miq/miq.py:788:0)

// UNIMPLEMENTED: function `render_miq_frames` has unannotated parameter(s): frames (core/general/miq/miq.py:800:0)

// UNIMPLEMENTED: return type of `_miq_open_avatar` cannot be determined uniquely from its return statements (core/general/miq/miq.py:911:0)

pub fn render_miq_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    opts: HashMap<String, Value>,
) -> Vec<u8> {
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut frame = src.convert("RGBA");
    let mut img = __xlate_index(
        &todo!("UNIMPLEMENTED: keyword arguments are not supported"),
        0 as i64,
    );
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: function `_miq_save_png` has unannotated parameter(s): img (core/general/miq/miq.py:931:0)

pub fn __data__MIQ_CUSTOM_EMOJI_TOKEN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<(a?):(\\w+):(\\d+)>"))
}

// UNIMPLEMENTED: function `_miq_sticker_renderable` has unannotated parameter(s): sticker (core/general/miq/miq.py:940:0)

// UNIMPLEMENTED: function `_miq_is_image_attachment` has unannotated parameter(s): att (core/general/miq/miq.py:947:0)

// UNIMPLEMENTED: function `_miq_line_message_has_media` has unannotated parameter(s): message (core/general/miq/miq.py:955:0)

pub fn __data__MIQ_STRAY_FILE() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            2 as i64,
        )
        .join("data")
        .join("miq.json")
    })
}

pub fn __data_MIQ_DEFAULT_PREFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("grayscale").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                ),
                (
                    ("color_text").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("flip").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("bold").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("full").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (("gif").to_string(), serde_json::to_value(&(false)).unwrap()),
                (("font").to_string(), serde_json::to_value(&(())).unwrap()),
                (
                    ("theme").to_string(),
                    serde_json::to_value(&("bw")).unwrap(),
                ),
                (
                    ("format").to_string(),
                    serde_json::to_value(&("random")).unwrap(),
                ),
                (
                    ("refuse").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __global__MIQ_DATA() -> &'static std::sync::Mutex<Option<Value>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__MIQ_LOCK() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: function _miq_lock: return type annotation has no Rust equivalent in v1 (core/general/miq/miq.py:994:0)

// UNIMPLEMENTED: function _miq_read_file: return type annotation has no Rust equivalent in v1 (core/general/miq/miq.py:1001:0)

pub fn _miq_write_file(payload: String) {
    {
        match std::fs::create_dir_all(
            &MIQ_FILE
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf(),
        ) {
            Ok(()) => (),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        }
    };
    let mut tmp = MIQ_FILE.with_file_name(&format!(
        "{}{}",
        MIQ_FILE
            .file_name()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ".tmp"
    ));
    let mut f = std::fs::File::create(&tmp).unwrap();
    {
        use std::io::Write;
        write!(f, "{}", payload).unwrap();
    };
    f.flush();
    os.fsync(f.fileno());
    std::fs::rename(&tmp, &MIQ_FILE).unwrap();
}

// UNIMPLEMENTED: function _miq_root: return type annotation has no Rust equivalent in v1 (core/general/miq/miq.py:1037:0)

// UNIMPLEMENTED: function miq_get_prefs: return type annotation has no Rust equivalent in v1 (core/general/miq/miq.py:1047:0)

pub fn miq_is_refusing(user_id: Option<i64>) -> bool {
    if user_id.is_none() {
        return false;
    }
    miq_get_prefs((user_id).unwrap())["refuse"]
}

// UNIMPLEMENTED: function `miq_save_prefs` has unannotated parameter(s): prefs (core/general/miq/miq.py:1076:0)

// UNIMPLEMENTED: function `miq_render_options` has unannotated parameter(s): prefs, bot_user (core/general/miq/miq.py:1095:0)

// UNIMPLEMENTED: function `is_miq_trigger` has unannotated parameter(s): message, bot_user (core/general/miq/miq.py:1112:0)

#[derive(Clone)]
pub struct MiqMixin {}
impl MiqMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn _miq_cooldown_ok(&self, user_id: i64) -> bool {
        let mut now = __xlate_monotonic();
        if now - self._miq_last.get(user_id, 0.0) < MIQ_COOLDOWN {
            return false;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/general/miq/miq.py:1138:8)
        if ((self._miq_last).len() as i64) > 500 {
            self._miq_last = self
                ._miq_last
                .items()
                .into_iter()
                .filter_map(|__comp_item| {
                    let (k, v) = __comp_item.clone();
                    if now - v < 60 {
                        Some((k, v))
                    } else {
                        None
                    }
                })
                .collect::<std::collections::HashMap<_, _>>();
        }
        true
    }
    pub fn _miq_pillow_missing(&self) {
        if !(self._levelup_pillow_warned) {
            self._levelup_pillow_warned = true;
            logger.warning(&format!(
                "{}",
                "MIQ: Pillow が未インストールです (pip install pillow)"
            ));
        }
    }
    // UNIMPLEMENTED: function `_miq_fetch_avatar_bytes` has unannotated parameter(s): author (core/general/miq/miq.py:1150:4)
    // UNIMPLEMENTED: function `_miq_output_view` has unannotated parameter(s): target (core/general/miq/miq.py:1158:4)
    // UNIMPLEMENTED: function `_miq_regenerate_file` has unannotated parameter(s): target, size_limit (core/general/miq/miq.py:1173:4)
    // UNIMPLEMENTED: function `_miq_create_done` has unannotated parameter(s): interaction (core/general/miq/miq.py:1217:4)
    // UNIMPLEMENTED: function `miq_context` has unannotated parameter(s): interaction, message (core/general/miq/miq.py:1246:4)
    // UNIMPLEMENTED: function `_miq_from_reply` has unannotated parameter(s): message (core/general/miq/miq.py:1297:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut MIQ_W, mut MIQ_H) = (1200, 630);
        let (mut MIQ_NEW_W, mut MIQ_NEW_H) = (1200, 675);
        let mut _MIQ_REPO_ROOT = _miq_repo_root();
        let mut _MIQ_FONT_DEFS = (
            (
                "mplus".to_string(),
                ("M PLUS Rounded 1c").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_MPLUS").ok()).clone();
                        if __v.is_some() {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("MPLUSRounded1c-Medium.ttf".to_string()),
                    _miq_af("MPLUSRounded1c-Regular.ttf".to_string()),
                    _miq_af("MPLUSRounded1c-Bold.ttf".to_string()),
                    _miq_af("mplus.ttf".to_string()),
                    "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Medium.ttf".to_string(),
                    "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Regular.ttf".to_string(),
                    "/usr/share/fonts/truetype/google-fonts/MPLUSRounded1c-Medium.ttf".to_string(),
                    "C:/Windows/Fonts/MPLUSRounded1c-Medium.ttf".to_string(),
                    __xlate_expandvars(
                        &"%LOCALAPPDATA%/Microsoft/Windows/Fonts/MPLUSRounded1c-Medium.ttf",
                    ),
                    __xlate_expanduser(&"~/.local/share/fonts/MPLUSRounded1c-Medium.ttf"),
                ),
            ),
            (
                "notosans".to_string(),
                ("Noto Sans JP").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_NOTOSANS").ok()).clone();
                        if __v.is_some() {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("NotoSansJP-Regular.ttf".to_string()),
                    _miq_af("NotoSansJP-Medium.ttf".to_string()),
                    _miq_af("NotoSansJP[wght].ttf".to_string()),
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Regular.otf".to_string(),
                ),
            ),
            (
                "notoserif".to_string(),
                ("Noto Serif JP").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_NOTOSERIF").ok()).clone();
                        if __v.is_some() {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("NotoSerifJP-Regular.ttf".to_string()),
                    _miq_af("NotoSerifJP-Medium.ttf".to_string()),
                    _miq_af("NotoSerifJP[wght].ttf".to_string()),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc".to_string(),
                    "/usr/share/fonts/truetype/noto/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJKjp-Regular.otf".to_string(),
                ),
            ),
            (
                "yugothic".to_string(),
                "游ゴシック".to_string(),
                (
                    "C:/Windows/Fonts/YuGothM.ttc".to_string(),
                    "C:/Windows/Fonts/YuGothR.ttc".to_string(),
                    "/System/Library/Fonts/Supplemental/YuGothic.ttc".to_string(),
                ),
            ),
            (
                "meiryo".to_string(),
                "メイリオ".to_string(),
                ("C:/Windows/Fonts/meiryo.ttc".to_string(),),
            ),
            (
                "hiragino".to_string(),
                "ヒラギノ角ゴ".to_string(),
                (
                    ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc").to_string(),
                    ("/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc").to_string(),
                ),
            ),
            (
                "hachi".to_string(),
                ("Hachi Maru Pop (リポジトリ同梱)").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_HACHI").ok()).clone();
                        if __v.is_some() {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    __data__MIQ_REPO_FONT(),
                ),
            ),
        );
        // UNIMPLEMENTED: annotated assignment `_MIQ_FONT_CMAP_CACHE` has an unsupported type annotation (core/general/miq/miq.py:290:0)
        // UNIMPLEMENTED: annotated assignment `_MIQ_FONT_OBJ_CACHE` has an unsupported type annotation (core/general/miq/miq.py:291:0)
        let mut MIQ_FILE = std::path::PathBuf::from({
            let __v = (std::env::var(&"MIQ_DATA_PATH").ok()).clone();
            if __v.is_some() {
                __v.unwrap()
            } else {
                _MIQ_REPO_ROOT.join("data").join("miq.json")
            }
        });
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
