//! グローバルチャットの荒らし対策（NG ワード・連投制限・サーバーごとのブロック）。
//!
//! 設定は core.support.guild_settings（bot_kv の namespace "guild_settings"）の "globalchat" セクションに保存する:
//!     {"ng_words": [...], "blocked_users": [user_id, ...], "blocked_guilds": [guild_id, ...]}
//! /setup のグローバルチャットの画面から編集する。新しい SQL は使わない。

use std::collections::HashMap;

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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/support/globalchat/globalchat_moderation.py:10:0)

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

pub fn normalize(text: String) -> String {
    text = unicodedata
        .normalize("NFKC", {
            let __v = (text).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        })
        .lower();
    let mut out: Vec<String> = Vec::new();
    for ch in text {
        let mut code = __xlate_ord(&ch);
        if {
            let __cmp_0 = code;
            (12449 <= __cmp_0) && (__cmp_0 <= 12534)
        } {
            ch = __xlate_chr(code - 96);
        }
        if !(ch.isspace()) {
            out.push(ch);
        }
    }
    out.join("")
}

pub fn find_ng_word(text: String, words: Vec<String>) -> Option<String> {
    let mut body = normalize(text);
    for word in words {
        let mut w = normalize(word);
        if {
            let __v = (w).clone();
            if !__v.is_empty() {
                body.contains(&w)
            } else {
                __v
            }
        } {
            return Some(word);
        }
    }
    None
}

pub fn parse_words(text: String) -> Vec<String> {
    let (mut seen, mut result) = (std::collections::HashSet::new(), vec![]);
    for part in {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .replace("、", ",")
    .replace("\n", ",")
    .split(",")
    {
        part = part.strip();
        if part && !seen.contains(&normalize(part)) {
            {
                seen.insert(normalize(part));
            };
            result.push(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
    }
    __xlate_slice_vec(&result, None, Some(MAX_WORDS as i64), None)
}

pub fn parse_ids(text: String) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    for part in {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .replace(",", " ")
    .replace("、", " ")
    .split()
    {
        part = part.strip("<@!&>#");
        if part.isdigit() && !result.contains(&(part as i64)) {
            result.push((part as i64));
        }
    }
    __xlate_slice_vec(&result, None, Some(MAX_BLOCKS as i64), None)
}

pub fn _int_list(value: &Value) -> Vec<i64> {
    if (value.is_array()) {
        {
            let __v = (value);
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
        .filter(|v| (v.is_i64() || v.is_u64()))
        .map(|v| v)
        .collect::<Vec<_>>()
    } else {
        vec![]
    }
}

pub fn settings(guild_id: i64) -> HashMap<String, Vec<Value>> {
    let mut raw = get_store().get(guild_id, SECTION);
    let mut words = raw.get("ng_words");
    HashMap::from([
        (
            "ng_words".to_string(),
            if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                words
                    .into_iter()
                    .filter(|w| {
                        todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    })
                    .map(|w| w)
                    .collect::<Vec<_>>()
            } else {
                vec![]
            },
        ),
        (
            "blocked_users".to_string(),
            _int_list(raw.get("blocked_users")),
        ),
        (
            "blocked_guilds".to_string(),
            _int_list(raw.get("blocked_guilds")),
        ),
    ])
}

// UNIMPLEMENTED: function save: return type annotation has no Rust equivalent in v1 (core/support/globalchat/globalchat_moderation.py:85:0)

pub fn is_blocked_by(target_guild_id: i64, user_id: i64, source_guild_id: i64) -> bool {
    let mut s = settings(target_guild_id);
    s.get("blocked_users")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "blocked_users")))
        .clone()
        .contains(&user_id)
        || s.get("blocked_guilds")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "blocked_guilds")))
            .clone()
            .contains(&source_guild_id)
}

#[derive(Debug)]
pub struct RateLimiter {
    pub clock: Option<Value>,
    pub _hits: Option<Value>,
    pub _until: HashMap<i64, f64>,
    pub _strikes: HashMap<i64, i64>,
}
impl RateLimiter {
    pub fn new(limit: i64, window: f64, cooldown: f64, max_cooldown: f64, clock: Value) -> Self {
        let mut __this = Self {
            clock: None,
            _hits: None,
            _until: std::collections::HashMap::new(),
            _strikes: std::collections::HashMap::new(),
        };
        __this.limit = limit;
        __this.window = window;
        __this.cooldown = cooldown;
        __this.max_cooldown = max_cooldown;
        __this.clock = Some(clock);
        __this._hits = Some(serde_json::to_value(&(defaultdict(deque))).unwrap());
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
                self._until
                    .get(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                    .clone()
                    - now,
                false,
            );
        }
        let mut hits = self._hits[user_id as usize];
        while {
            let __v = (hits).clone();
            if __truthy(&__v) {
                now - (hits)
                    .get((0) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()
                    > self.window
            } else {
                __v
            }
        } {
            hits.popleft();
        }
        if __len(&hits) >= self.limit {
            self._strikes
                .get(&user_id)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                .clone() += 1;
            let mut length = std::cmp::min(
                self.cooldown
                    * self
                        ._strikes
                        .get(&user_id)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                        .clone(),
                self.max_cooldown,
            );
            self._until.insert(user_id, now + length);
            hits.clear();
            return (false, length, true);
        }
        if !(__truthy(&hits)) && now - until > self.max_cooldown {
            self._strikes.remove(&user_id).unwrap_or(());
        }
        hits.push(now);
        (true, 0.0, false)
    }
}

fn main() {}
