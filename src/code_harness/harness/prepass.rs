//! Deterministic project map, computed by the harness before a run.
//!
//! Measured failure (2026-11-30): on an open-ended "review this repo" task
//! the model spent most of its step budget and context re-deriving basic
//! facts — the file tree, which files are big, where the entry points are,
//! how tests run — and reached the step limit with zero findings. Those
//! facts are deterministic, so the harness measures them itself (zero
//! model steps) and injects the map into the system prompt. The model's
//! budget is then spent reading code, not surveying.
//!
//! The map is bounded and never raises: on any failure it returns "".

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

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

// import json (mapped)

// import os (mapped)

// import subprocess (mapped)

// import pathlib (mapped)

pub use crate::code_harness::harness::tools::is_denied;

pub const MAX_MAP_CHARS: i64 = 6000;

pub const _MAX_COUNT_BYTES: i64 = 2000000;

pub fn _git_files(root: &PathBuf) -> Option<Vec<String>> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (proc) escape into enclosing scope (code-harness/harness/prepass.py:27:4)
    if proc.returncode != 0 {
        return { None };
    }
    proc.stdout
        .splitlines()
        .into_iter()
        .filter(|line| line.strip())
        .map(|line| line)
        .collect::<Vec<_>>()
}

pub fn _walk_files(root: &PathBuf) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (dirpath, dirnames, filenames) in os.walk(root) {
        // UNIMPLEMENTED: assignment target is unsupported (code-harness/harness/prepass.py:40:8)
        for name in {
            let mut __v = filenames.clone();
            __v.sort();
            if false {
                __v.reverse();
            }
            __v
        } {
            out.push(format!(
                "{}",
                std::path::PathBuf::from(dirpath)
                    .join(name)
                    .relative_to(root)
            ));
        }
    }
    out
}

pub fn _child_repos(root: &PathBuf) -> Vec<PathBuf> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<PathBuf>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<PathBuf>> {
                return Some({
                    let mut __v = std::fs::read_dir(root)
                        .unwrap_or_else(|__e| __xlate_raise("OSError", __e.to_string()))
                        .filter_map(|__e| __e.ok().map(|__e| __e.path()))
                        .collect::<Vec<std::path::PathBuf>>()
                        .iter()
                        .cloned()
                        .filter(|p| p.is_dir() && p.join(".git").exists())
                        .map(|p| p)
                        .clone();
                    __v.sort();
                    if false {
                        __v.reverse();
                    }
                    __v
                });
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
                    if __xlate_exc_matches(&__exc, "OSError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<PathBuf>> {
                                return Some(Vec::<PathBuf>::new());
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
    unreachable!();
}

pub fn _count_lines(path: &PathBuf) -> Option<i64> {
    let mut data: Vec<u8> = Vec::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Option<i64>> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<i64>> {
                if path.stat().st_size > _MAX_COUNT_BYTES {
                    return Some({ None });
                }
                data = std::fs::read(path).unwrap();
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
                    if __xlate_exc_matches(&__exc, "OSError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<i64>> {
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
    if __xlate_slice_vec(&data, None, Some(8192 as i64), None).contains(&(vec![0u8])) {
        return { None };
    }
    if !(!(data).is_empty()) {
        return Some(0);
    }
    Some(
        {
            let __v = vec![10u8];
            data.iter().filter(|__x| *__x == &__v).count() as i64
        } + (if data.ends_with(&vec![10u8]) { 0 } else { 1 }),
    )
}

pub fn _repo_map(root: &PathBuf, prefix: String) -> String {
    let mut files = _git_files(root);
    if files.is_none() {
        files = Some(_walk_files(root));
    }
    files = Some(
        files
            .clone()
            .unwrap()
            .iter()
            .filter(|f| {
                !(is_denied(&(std::path::PathBuf::from((**f)))))
                    && !((**f).starts_with(&".ago-harness/"))
            })
            .map(|f| (*f).clone())
            .collect::<Vec<_>>(),
    );
    let mut lines_by_file: HashMap<String, i64> = HashMap::new();
    let mut binary = 0;
    for rel in files.clone().unwrap() {
        let mut n = _count_lines(__truediv((root as f64), (rel as f64)));
        if n.is_none() {
            binary += 1;
        } else {
            lines_by_file.insert(rel, n.unwrap());
        }
    }
    let mut total_lines = lines_by_file
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .sum::<i64>();
    let mut out = vec![format!(
        "{}files: {} ({} text, {} binary/other), total lines: {}",
        prefix,
        ((files.clone().unwrap()).len() as i64),
        ((lines_by_file).len() as i64),
        binary,
        total_lines
    )];
    let mut dirs: HashMap<String, Vec<i64>> = HashMap::new();
    for rel in files.clone().unwrap() {
        let mut top = if rel.contains("/") {
            __xlate_index(
                &rel.split(&"/")
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>(),
                0 as i64,
            )
        } else {
            "(root)".to_string()
        };
        let mut d = dirs.entry(top).or_insert(vec![0, 0]).clone();
        __xlate_index(&d, 0 as i64) += 1;
        __xlate_index(&d, 1 as i64) += lines_by_file.get(&rel).cloned().unwrap_or(0);
    }
    if !(dirs).is_empty() {
        out.push(("by directory (files / lines):").to_string());
        for (name, (fc, lc)) in __xlate_slice_vec(
            &{
                let mut __v = dirs
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<_>>()
                    .clone();
                let __kf = |kv| -kv[1 as usize][1 as usize];
                __v.sort_by(|__a, __b| {
                    __kf(__a)
                        .partial_cmp(&__kf(__b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                if false {
                    __v.reverse();
                }
                __v
            },
            None,
            Some(12 as i64),
            None,
        ) {
            out.push(format!("  {}: {} / {}", name, fc, lc));
        }
    }
    let mut largest = __xlate_slice_vec(
        &{
            let mut __v = lines_by_file
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .clone();
            let __kf = |kv| -kv[1 as usize];
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        },
        None,
        Some(12 as i64),
        None,
    );
    if !(largest).is_empty() {
        out.push(("largest files (lines):").to_string());
        for (rel, n) in largest {
            out.push(format!("  {}  {}", __xlate_pyformat_i64(n, ">7"), rel));
        }
    }
    let mut detected = _detect_commands(
        root,
        files
            .clone()
            .unwrap()
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>(),
    );
    if !(detected).is_empty() {
        out.push(("detected commands / entry points:").to_string());
        out.extend(detected.iter().cloned().map(|d| format!("  {}", d)));
    }
    out.join("\n")
}

pub fn _detect_commands(root: &PathBuf, files: HashSet<String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if files.contains("package.json") {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_9: Option<Vec<String>> = None;
            let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Vec<String>> {
                    let mut pkg = serde_json::from_str::<serde_json::Value>(
                        &std::fs::read_to_string(__truediv((root as f64), ("package.json" as f64)))
                            .unwrap(),
                    )
                    .unwrap();
                    let mut scripts = {
                        let __v = (__get(&pkg, "scripts")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::Value::Object(vec![].into_iter().collect())
                        }
                    };
                    for key in {
                        let __t = ((
                            "test".to_string(),
                            "build".to_string(),
                            "lint".to_string(),
                            "typecheck".to_string(),
                            "dev".to_string(),
                            "start".to_string(),
                        ));
                        vec![
                            __t.0.clone(),
                            __t.1.clone(),
                            __t.2.clone(),
                            __t.3.clone(),
                            __t.4.clone(),
                            __t.5.clone(),
                        ]
                        .into_iter()
                    } {
                        if scripts.get(&key).is_some() {
                            found.push(format!(
                                "npm run {}: {}",
                                key,
                                __xlate_slice_str(
                                    &__str_of(
                                        &(scripts)
                                            .get(key.as_str())
                                            .unwrap_or_else(|| __xlate_raise(
                                                "KeyError",
                                                format!("'{}'", key.as_str())
                                            ))
                                            .clone()
                                    ),
                                    None,
                                    Some(80 as i64),
                                    None
                                )
                            ));
                        }
                    }
                    if __truthy(&(__get(&pkg, "main"))) {
                        found.push(format!(
                            "package.json main: {}",
                            __str_of(
                                &(pkg)
                                    .get("main")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "main")
                                    ))
                                    .clone()
                            )
                        ));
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
                        if __xlate_exc_matches(&__exc, "OSError|ValueError") {
                            let __h_res_11 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> { None }),
                            );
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
    for (marker, note) in {
        let __t = ((
            (
                "pyproject.toml".to_string(),
                ("python project (pyproject.toml)").to_string(),
            ),
            (
                "pytest.ini".to_string(),
                ("pytest configured (pytest.ini)").to_string(),
            ),
            (
                "setup.cfg".to_string(),
                ("python project (setup.cfg)").to_string(),
            ),
            (
                "Cargo.toml".to_string(),
                ("rust project (Cargo.toml)").to_string(),
            ),
            ("go.mod".to_string(), ("go project (go.mod)").to_string()),
            ("Makefile".to_string(), ("Makefile present").to_string()),
        ));
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
            __t.5.clone(),
        ]
        .into_iter()
    } {
        if files.contains(&marker) {
            found.push(note.clone());
        }
    }
    if files
        .iter()
        .any(|f| (*f).starts_with(&"tests/") || (*f).starts_with(&"test/"))
    {
        found.push(("tests directory present").to_string());
    }
    for readme in {
        let __t = ((
            "README.md".to_string(),
            "README.rst".to_string(),
            "README.txt".to_string(),
            "README".to_string(),
        ));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        if files.contains(&readme) {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (line) escape into enclosing scope (code-harness/harness/prepass.py:138:12)
            break;
        }
    }
    found
}

// UNIMPLEMENTED: function `build_project_map` has unannotated parameter(s): root (code-harness/harness/prepass.py:149:0)

fn main() {}
