//! グローバルチャットの荒らし対策（NG ワード・連投制限・サーバーごとのブロック）。
//!
//! 設定は core.support.guild_settings（bot_kv の namespace "guild_settings"）の "globalchat" セクションに保存する:
//!     {"ng_words": [...], "blocked_users": [user_id, ...], "blocked_guilds": [guild_id, ...]}
//! /setup のグローバルチャットの画面から編集する。新しい SQL は使わない。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct __XlateDeque<T> {
    items: std::collections::VecDeque<T>,
    maxlen: Option<i64>,
}
impl<T> __XlateDeque<T> {
    pub fn new(maxlen: Option<i64>) -> Self {
        if let Some(__m) = maxlen {
            if __m < 0 {
                __xlate_raise("ValueError", "maxlen must be non-negative".to_string());
            }
        }
        Self {
            items: std::collections::VecDeque::new(),
            maxlen,
        }
    }
    pub fn from_vec(__v: Vec<T>, maxlen: Option<i64>) -> Self {
        let mut __d = Self::new(maxlen);
        for __x in __v {
            __d.append(__x);
        }
        __d
    }
    pub fn append(&mut self, __x: T) {
        if self.maxlen == Some(0) {
            return;
        }
        self.items.push_back(__x);
        if let Some(__m) = self.maxlen {
            while self.items.len() as i64 > __m {
                self.items.pop_front();
            }
        }
    }
    pub fn appendleft(&mut self, __x: T) {
        if self.maxlen == Some(0) {
            return;
        }
        self.items.push_front(__x);
        if let Some(__m) = self.maxlen {
            while self.items.len() as i64 > __m {
                self.items.pop_back();
            }
        }
    }
    pub fn extend(&mut self, __v: Vec<T>) {
        for __x in __v {
            self.append(__x);
        }
    }
    pub fn extendleft(&mut self, __v: Vec<T>) {
        for __x in __v {
            self.appendleft(__x);
        }
    }
    pub fn pop(&mut self) -> T {
        match self.items.pop_back() {
            Some(__x) => __x,
            None => __xlate_raise("IndexError", "pop from an empty deque".to_string()),
        }
    }
    pub fn popleft(&mut self) -> T {
        match self.items.pop_front() {
            Some(__x) => __x,
            None => __xlate_raise("IndexError", "pop from an empty deque".to_string()),
        }
    }
    pub fn set(&mut self, __idx: i64, __x: T) {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items[__i as usize] = __x;
    }
    pub fn remove_at(&mut self, __idx: i64) {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items.remove(__i as usize);
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
    pub fn reverse(&mut self) {
        self.items.make_contiguous().reverse();
    }
    pub fn rotate(&mut self, __n: i64) {
        let __len = self.items.len() as i64;
        if __len <= 1 {
            return;
        }
        let __k = __n.rem_euclid(__len) as usize;
        self.items.rotate_right(__k);
    }
    pub fn len(&self) -> i64 {
        self.items.len() as i64
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn maxlen(&self) -> Option<i64> {
        self.maxlen
    }
}
impl<T: Clone> __XlateDeque<T> {
    pub fn to_vec(&self) -> Vec<T> {
        self.items.iter().cloned().collect()
    }
    pub fn copy(&self) -> Self {
        self.clone()
    }
    pub fn get(&self, __idx: i64) -> T {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items[__i as usize].clone()
    }
}
impl<T: PartialEq> __XlateDeque<T> {
    pub fn contains(&self, __x: &T) -> bool {
        self.items.contains(__x)
    }
    pub fn count(&self, __x: &T) -> i64 {
        self.items.iter().filter(|__y| *__y == __x).count() as i64
    }
    pub fn remove(&mut self, __x: &T, __msg: String) {
        match self.items.iter().position(|__y| __y == __x) {
            Some(__i) => {
                self.items.remove(__i);
            }
            None => __xlate_raise("ValueError", __msg),
        }
    }
    pub fn index_of(&self, __x: &T, __start: i64, __stop: Option<i64>, __msg: String) -> i64 {
        let __len = self.items.len() as i64;
        let mut __s = if __start < 0 {
            __len + __start
        } else {
            __start
        };
        if __s < 0 {
            __s = 0;
        }
        let mut __e = match __stop {
            None => __len,
            Some(__v) => {
                if __v < 0 {
                    __len + __v
                } else {
                    __v
                }
            }
        };
        if __e > __len {
            __e = __len;
        }
        let mut __i = __s;
        while __i < __e {
            if &self.items[__i as usize] == __x {
                return __i;
            }
            __i += 1;
        }
        __xlate_raise("ValueError", __msg)
    }
}
impl<T: std::fmt::Debug> std::fmt::Display for __XlateDeque<T> {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // CPython repr: deque([1, 2]) / deque([1, 2], maxlen=3).
        // Element Debug matches repr for the modelled scalar
        // and container element types.
        let __items: Vec<String> = self.items.iter().map(|__x| format!("{:?}", __x)).collect();
        match self.maxlen {
            Some(__m) => write!(__f, "deque([{}], maxlen={})", __items.join(", "), __m),
            None => write!(__f, "deque([{}])", __items.join(", ")),
        }
    }
}
impl<T: PartialEq> PartialEq for __XlateDeque<T> {
    fn eq(&self, __other: &Self) -> bool {
        self.items == __other.items
    }
}
impl<T: serde::Serialize> serde::Serialize for __XlateDeque<T> {
    fn serialize<S: serde::Serializer>(&self, __serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut __seq = __serializer.serialize_seq(Some(self.items.len()))?;
        for __x in &self.items {
            __seq.serialize_element(__x)?;
        }
        __seq.end()
    }
}

fn __xlate_unicode_normalize(__form: &str, __s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match __form {
        "NFC" => __s.nfc().collect(),
        "NFD" => __s.nfd().collect(),
        "NFKC" => __s.nfkc().collect(),
        "NFKD" => __s.nfkd().collect(),
        _ => __xlate_raise(
            "ValueError",
            format!("invalid normalization form {:?}", __form),
        ),
    }
}
fn __xlate_html_unescape(__s: &str) -> String {
    fn named(__name: &str) -> Option<&'static str> {
        Some(match __name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => "\u{a0}",
            "copy" => "\u{a9}",
            "reg" => "\u{ae}",
            "trade" => "\u{2122}",
            "hellip" => "\u{2026}",
            "mdash" => "\u{2014}",
            "ndash" => "\u{2013}",
            "lsquo" => "\u{2018}",
            "rsquo" => "\u{2019}",
            "ldquo" => "\u{201c}",
            "rdquo" => "\u{201d}",
            "laquo" => "\u{ab}",
            "raquo" => "\u{bb}",
            "times" => "\u{d7}",
            "divide" => "\u{f7}",
            "plusmn" => "\u{b1}",
            "deg" => "\u{b0}",
            "micro" => "\u{b5}",
            "para" => "\u{b6}",
            "middot" => "\u{b7}",
            "bull" => "\u{2022}",
            "dagger" => "\u{2020}",
            "Dagger" => "\u{2021}",
            "permil" => "\u{2030}",
            "prime" => "\u{2032}",
            "Prime" => "\u{2033}",
            "euro" => "\u{20ac}",
            "pound" => "\u{a3}",
            "yen" => "\u{a5}",
            "cent" => "\u{a2}",
            "curren" => "\u{a4}",
            "sect" => "\u{a7}",
            "uml" => "\u{a8}",
            "ordf" => "\u{aa}",
            "ordm" => "\u{ba}",
            "iexcl" => "\u{a1}",
            "iquest" => "\u{bf}",
            "szlig" => "\u{df}",
            "agrave" => "\u{e0}",
            "aacute" => "\u{e1}",
            "acirc" => "\u{e2}",
            "atilde" => "\u{e3}",
            "auml" => "\u{e4}",
            "aring" => "\u{e5}",
            "aelig" => "\u{e6}",
            "ccedil" => "\u{e7}",
            "egrave" => "\u{e8}",
            "eacute" => "\u{e9}",
            "ecirc" => "\u{ea}",
            "euml" => "\u{eb}",
            "igrave" => "\u{ec}",
            "iacute" => "\u{ed}",
            "icirc" => "\u{ee}",
            "iuml" => "\u{ef}",
            "ntilde" => "\u{f1}",
            "ograve" => "\u{f2}",
            "oacute" => "\u{f3}",
            "ocirc" => "\u{f4}",
            "otilde" => "\u{f5}",
            "ouml" => "\u{f6}",
            "oslash" => "\u{f8}",
            "ugrave" => "\u{f9}",
            "uacute" => "\u{fa}",
            "ucirc" => "\u{fb}",
            "uuml" => "\u{fc}",
            "yacute" => "\u{fd}",
            "yuml" => "\u{ff}",
            "alpha" => "\u{3b1}",
            "beta" => "\u{3b2}",
            "gamma" => "\u{3b3}",
            "delta" => "\u{3b4}",
            "epsilon" => "\u{3b5}",
            "lambda" => "\u{3bb}",
            "mu" => "\u{3bc}",
            "pi" => "\u{3c0}",
            "sigma" => "\u{3c3}",
            "omega" => "\u{3c9}",
            "infin" => "\u{221e}",
            "ne" => "\u{2260}",
            "le" => "\u{2264}",
            "ge" => "\u{2265}",
            "minus" => "\u{2212}",
            "lowast" => "\u{2217}",
            "radic" => "\u{221a}",
            "prop" => "\u{221d}",
            "part" => "\u{2202}",
            "int" => "\u{222b}",
            "asymp" => "\u{2248}",
            "equiv" => "\u{2261}",
            "isin" => "\u{2208}",
            "notin" => "\u{2209}",
            "prod" => "\u{220f}",
            "sum" => "\u{2211}",
            "larr" => "\u{2190}",
            "uarr" => "\u{2191}",
            "rarr" => "\u{2192}",
            "darr" => "\u{2193}",
            "harr" => "\u{2194}",
            "spades" => "\u{2660}",
            "clubs" => "\u{2663}",
            "hearts" => "\u{2665}",
            "diams" => "\u{2666}",
            "check" => "\u{2713}",
            "cross" => "\u{2717}",
            "star" => "\u{2605}",
            "phone" => "\u{260e}",
            "female" => "\u{2640}",
            "male" => "\u{2642}",
            "music" => "\u{266b}",
            _ => return None,
        })
    }
    let mut __out = String::new();
    let mut __rest = __s;
    while let Some(__amp) = __rest.find('&') {
        __out.push_str(&__rest[..__amp]);
        let __tail = &__rest[__amp + 1..];
        let __semi = __tail.find(';').filter(|__i| *__i <= 32);
        match __semi {
            Some(__i) => {
                let __ent = &__tail[..__i];
                let __decoded: Option<String> = if let Some(__num) = __ent.strip_prefix('#') {
                    let __cp = if let Some(__hex) = __num.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(__hex, 16).ok()
                    } else {
                        __num.parse::<u32>().ok()
                    };
                    __cp.and_then(char::from_u32).map(|__c| __c.to_string())
                } else {
                    named(__ent).map(|__v| __v.to_string())
                };
                match __decoded {
                    Some(__d) => {
                        __out.push_str(&__d);
                        __rest = &__tail[__i + 1..];
                    }
                    None => {
                        __out.push('&');
                        __rest = __tail;
                    }
                }
            }
            None => {
                __out.push('&');
                __rest = __tail;
            }
        }
    }
    __out.push_str(__rest);
    __out
}
fn __xlate_html_escape(__s: &str, __quote: bool) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '&' => __out.push_str("&amp;"),
            '<' => __out.push_str("&lt;"),
            '>' => __out.push_str("&gt;"),
            '"' if __quote => __out.push_str("&quot;"),
            '\'' if __quote => __out.push_str("&#x27;"),
            _ => __out.push(__c),
        }
    }
    __out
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

// import time (mapped)

// import unicodedata (mapped)

// import collections (mapped)

// typing import (Any, Iterable, Optional) (erased)

pub use crate::core::support::guild_settings::get_store;

pub const SECTION: &str = "globalchat";

pub const MAX_WORDS: i64 = 100;

pub const MAX_BLOCKS: i64 = 100;

pub const DEFAULT_NG_WORDS: (&str, &str, &str, &str, &str, &str, &str, &str, &str) = (
    "死ね",
    "殺す",
    "消えろ",
    "ちんこ",
    "まんこ",
    "fuck",
    "nigger",
    "discord.gg/",
    "discord.com/invite/",
);

pub fn normalize(mut text: String) -> String {
    text = __xlate_unicode_normalize(&"NFKC", &{
        let __v = (text).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    })
    .to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for ch in text.chars().map(|__c| __c.to_string()) {
        let mut code = __xlate_ord(&ch);
        if {
            let __cmp_0 = code;
            (12449 <= __cmp_0) && (__cmp_0 <= 12534)
        } {
            ch = __xlate_chr(code - 96);
        }
        if !(!ch.is_empty() && ch.chars().all(|__c| __c.is_whitespace())) {
            out.push(ch.clone());
        }
    }
    out.join("")
}

pub fn find_ng_word(text: String, words: Vec<String>) -> Option<String> {
    let mut body = normalize(text);
    for word in words {
        let mut w = normalize(word);
        if __truthy(
            &({
                let __v = (w).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(body.contains(&w))).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            return Some(word);
        }
    }
    {
        None
    }
}

pub fn parse_words(text: String) -> Vec<String> {
    let (mut seen, mut result) = (std::collections::HashSet::new(), vec![]);
    for part in {
        let __v = (text).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .replace("、", ",")
    .replace("\n", ",")
    .split(&",")
    .map(|__s| __s.to_string())
    .collect::<Vec<String>>()
    {
        part = part.trim().to_string();
        if __truthy(
            &({
                let __v = (part).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(!seen.contains(&normalize(part)))).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            {
                seen.insert(serde_json::to_value(&(normalize(part))).unwrap());
            };
            result.push(__xlate_slice_str(&part, None, Some(50 as i64), None));
        }
    }
    __xlate_slice_vec(&result, None, Some(MAX_WORDS as i64), None)
}

pub fn parse_ids(text: String) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    for part in {
        let __v = (text).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .replace(",", " ")
    .replace("、", " ")
    .split_whitespace()
    .map(|__s| __s.to_string())
    .collect::<Vec<String>>()
    {
        part = {
            let __chars = "<@!&>#";
            part.trim_matches(|__c: char| __chars.contains(__c))
                .to_string()
        };
        if ((!part.is_empty() && part.chars().all(|__c| __c.is_numeric()))
            && !result.contains(&(__xlate_parse_int(&part))))
        {
            result.push(__xlate_parse_int(&part));
        }
    }
    __xlate_slice_vec(&result, None, Some(MAX_BLOCKS as i64), None)
}

pub fn _int_list(value: &Value) -> Vec<i64> {
    {
        let __src: Vec<Value> = (if (value.is_array()) {
            value
                .as_array()
                .unwrap()
                .clone()
                .iter()
                .filter(|v| {
                    ({
                        let __v = &(**v);
                        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
                    })
                })
                .map(|v| (*v).clone())
                .collect::<Vec<_>>()
        } else {
            {
                let __src: Vec<String> = (vec![]);
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            }
        });
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<Vec<i64>>()
    }
}

pub fn settings(guild_id: i64) -> HashMap<String, Vec<Value>> {
    let mut raw = get_store().get(guild_id, SECTION.to_string());
    let mut words = (__get(&raw, "ng_words")).clone();
    HashMap::from([
        (
            "ng_words".to_string(),
            if (words.is_array()) {
                words
                    .as_array()
                    .unwrap()
                    .clone()
                    .iter()
                    .filter(|w| {
                        ({
                            let __v = &(**w);
                            (__v.is_string())
                        })
                    })
                    .map(|w| (*w).clone())
                    .collect::<Vec<_>>()
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            },
        ),
        ("blocked_users".to_string(), {
            let __src: Vec<i64> = (_int_list(__get(&raw, "blocked_users")));
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        }),
        ("blocked_guilds".to_string(), {
            let __src: Vec<i64> = (_int_list(__get(&raw, "blocked_guilds")));
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        }),
    ])
}

pub async fn save(
    guild_id: i64,
    ng_words: Vec<String>,
    blocked_users: Vec<i64>,
    blocked_guilds: Vec<i64>,
) -> Value {
    (get_store().update(
        guild_id,
        SECTION.to_string(),
        false,
        (serde_json::Value::Object(
            vec![
                (
                    ("ng_words").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = (ng_words).clone();
                            if !(__v).is_empty() {
                                Some(__v)
                            } else {
                                {
                                    let _ = (());
                                    None
                                }
                            }
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("blocked_users").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = (blocked_users).clone();
                            if !(__v).is_empty() {
                                Some(__v)
                            } else {
                                {
                                    let _ = (());
                                    None
                                }
                            }
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("blocked_guilds").to_string(),
                    serde_json::to_value(
                        &({
                            let __v = (blocked_guilds).clone();
                            if !(__v).is_empty() {
                                Some(__v)
                            } else {
                                {
                                    let _ = (());
                                    None
                                }
                            }
                        }),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .as_bool()
        .unwrap(),
    ))
    .await
}

pub fn is_blocked_by(target_guild_id: i64, user_id: i64, source_guild_id: i64) -> bool {
    let mut s = settings(target_guild_id);
    ((s).get("blocked_users")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "blocked_users")))
        .clone()
        .contains(&(serde_json::to_value(&(user_id)).unwrap()))
        || (s)
            .get("blocked_guilds")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "blocked_guilds")))
            .clone()
            .contains(&(serde_json::to_value(&(source_guild_id)).unwrap())))
}

pub struct RateLimiter {
    pub clock: Option<Value>,
    pub _hits: HashMap<i64, __XlateDeque<Value>>,
    pub _until: HashMap<i64, f64>,
    pub _strikes: HashMap<i64, i64>,
}
impl RateLimiter {
    pub fn __xlate_placeholder() -> Self {
        Self {
            clock: None,
            _hits: std::collections::HashMap::new(),
            _until: std::collections::HashMap::new(),
            _strikes: std::collections::HashMap::new(),
        }
    }
    pub fn new(limit: i64, window: f64, cooldown: f64, max_cooldown: f64, clock: Value) -> Self {
        let mut __this = Self {
            clock: None,
            _hits: std::collections::HashMap::new(),
            _until: std::collections::HashMap::new(),
            _strikes: std::collections::HashMap::new(),
        };
        __this.limit = limit;
        __this.window = window;
        __this.cooldown = cooldown;
        __this.max_cooldown = max_cooldown;
        __this.clock = Some(clock);
        __this._hits = defaultdict(deque);
        __this._until = HashMap::new();
        __this._strikes = defaultdict(int);
        __this
    }
    pub fn check(&mut self, user_id: i64) -> (bool, f64, bool) {
        let mut now = self.clock();
        let mut until = self._until.get(&user_id).cloned().unwrap_or(0.0);
        if now < until {
            self._until.insert(
                user_id,
                std::cmp::min(
                    until + __truediv((self.cooldown as f64), 2.0),
                    now + self.max_cooldown,
                ),
            );
            return (
                false,
                (self._until)
                    .get(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                    .clone()
                    - now,
                false,
            );
        }
        let mut hits = (self._hits)
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone();
        while __truthy(
            &({
                let __v = (hits).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(now - (hits).get(0 as i64) > self.window)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            (hits).popleft();
        }
        if ((hits).len() as i64) >= self.limit {
            {
                let __v = 1;
                let __slot = self
                    ._strikes
                    .get_mut(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                *__slot += __v;
            }
            let mut length = std::cmp::min(
                self.cooldown
                    * (self._strikes)
                        .get(&user_id)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                        .clone(),
                self.max_cooldown,
            );
            self._until.insert(user_id, now + length);
            (hits).clear();
            return (false, length, true);
        }
        if (!(!(hits).is_empty()) && now - until > self.max_cooldown) {
            self._strikes
                .remove(&user_id)
                .map(|__v| Some(__v))
                .unwrap_or({
                    let _ = (());
                    None
                });
        }
        hits.push(now);
        (true, 0.0, false)
    }
}

fn main() {}
