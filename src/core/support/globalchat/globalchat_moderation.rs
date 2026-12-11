//! グローバルチャットの荒らし対策（NG ワード・連投制限・サーバーごとのブロック）。
//!
//! 設定は core.support.guild_settings（bot_kv の namespace "guild_settings"）の "globalchat" セクションに保存する:
//!     {"ng_words": [...], "blocked_users": [user_id, ...], "blocked_guilds": [guild_id, ...]}
//! /setup のグローバルチャットの画面から編集する。新しい SQL は使わない。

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
    let mut out = vec![];
    for ch in text.chars().map(|__c| __c.to_string()) {
        let mut code = ord(ch);
        if {
            let __cmp_0 = code;
            (12449 <= __cmp_0) && (__cmp_0 <= 12534)
        } {
            ch = chr(code - 96);
        }
        if !(!ch.is_empty() && ch.chars().all(|__c| __c.is_whitespace())) {
            out.push(ch);
        }
    }
    out.join("")
}

// UNIMPLEMENTED: function `find_ng_word` has unannotated parameter(s): words (core/support/globalchat/globalchat_moderation.py:40:0)

pub fn parse_words(text: String) -> Vec<String> {
    let (mut seen, mut result) = (set(), vec![]);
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
            seen.add(normalize(part));
            result.push(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
    }
    todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")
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

// UNIMPLEMENTED: function `_int_list` has unannotated parameter(s): value (core/support/globalchat/globalchat_moderation.py:71:0)

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (core/support/globalchat/globalchat_moderation.py:75:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/globalchat/globalchat_moderation.py:85:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/globalchat/globalchat_moderation.py:90:0)

// UNIMPLEMENTED: class RateLimiter: field `clock` has no usable type annotation (from the __init__ parameter) (core/support/globalchat/globalchat_moderation.py:96:0)

fn main() {}
