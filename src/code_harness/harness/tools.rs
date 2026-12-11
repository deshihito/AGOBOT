//! Tools and guard for AGO CODE HARNESS.
//!
//! Guard rules (DESIGN.md §5/§6):
//! - Every file path is resolved inside the project root; escaping is refused.
//! - Denylisted files (.env*, keys, credentials) cannot be read through any
//!   tool, including run_command output paths and search results.
//! - write_file is create-only; existing files change through edit_file with
//!   an exact-match old_text (no whole-file overwrite, no ambiguous edits).
//! - run_command runs with credentials scrubbed from the environment.
//! - web_fetch refuses private/loopback addresses (SSRF guard).

fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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

// UNIMPLEMENTED: import `html` has no Rust mapping (code-harness/harness/tools.py:14:0)

// UNIMPLEMENTED: import `ipaddress` has no Rust mapping (code-harness/harness/tools.py:15:0)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (code-harness/harness/tools.py:19:0)

// import subprocess (mapped)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (code-harness/harness/tools.py:21:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/tools.py:22:0)

// UNIMPLEMENTED: import `html.parser` has no Rust mapping (code-harness/harness/tools.py:23:0)

// import pathlib (mapped)

pub const MAX_READ_CHARS: i64 = 20000;

pub const MAX_OUTPUT_CHARS: i64 = 8000;

pub const MAX_LIST_ENTRIES: i64 = 400;

pub fn is_denied(path: Path) -> bool {
    let mut name = path.name;
    DENY_BASENAME_PATTERNS.into_iter().any(|p| *p.search(name))
}

pub fn _truncate(text: String, limit: i64) -> String {
    if ((text).chars().count() as i64) <= limit {
        return text;
    }
    format!(
        "{}{}",
        __xlate_slice_str(&text, None, Some(limit as i64), None),
        format!(
            "\n... [truncated, {} more chars]",
            ((text).chars().count() as i64) - limit
        )
    )
}

// UNIMPLEMENTED: class GuardError: inheritance from RuntimeError is not supported in v1 (code-harness/harness/tools.py:53:0)

// UNIMPLEMENTED: class ToolExecutor: field `root` has no usable type annotation (from the __init__ parameter) (code-harness/harness/tools.py:57:0)

// UNIMPLEMENTED: class _DDGParser: inheritance from HTMLParser is not supported in v1 (code-harness/harness/tools.py:301:0)

// UNIMPLEMENTED: class _BingParser: inheritance from HTMLParser is not supported in v1 (code-harness/harness/tools.py:332:0)

pub fn _bing_unwrap(url: String) -> String {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<String> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<String> {
                let mut q = urllib.parse.parse_qs(urllib.parse.urlparse(url).query);
                let mut u = todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type");
                if u.startswith("a1") && ((u).len() as i64) > 10 {
                    // UNIMPLEMENTED: import `base64` has no Rust mapping (code-harness/harness/tools.py:387:12)
                    let mut raw = base64.urlsafe_b64decode(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") + "=" * __pymod(-((todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")).len() as i64), 4));
                    let mut real = raw.decode("utf-8");
                    if real.startswith("http") {
                        return Some(real);
                    }
                }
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
                            || -> Option<String> { None },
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
    url
}

// UNIMPLEMENTED: function _parse_bing: return type annotation has no Rust equivalent in v1 (code-harness/harness/tools.py:397:0)

// UNIMPLEMENTED: function _parse_ddg: return type annotation has no Rust equivalent in v1 (code-harness/harness/tools.py:409:0)

// UNIMPLEMENTED: class _TextExtractor: inheritance from HTMLParser is not supported in v1 (code-harness/harness/tools.py:421:0)

pub fn _html_to_text(page: String) -> String {
    let mut parser = _TextExtractor::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<String> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                parser.feed(page);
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
                            || -> Option<String> { None },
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
    let mut text = parser.parts.join("");
    regex::Regex::new(&"\\n{3,}")
        .unwrap()
        .replace_all(
            &regex::Regex::new(&"[ \\t]+")
                .unwrap()
                .replace_all(&text, " ".as_str())
                .into_owned(),
            "\n\n".as_str(),
        )
        .into_owned()
}

// UNIMPLEMENTED: function `_fn` has unannotated parameter(s): properties (code-harness/harness/tools.py:454:0)

// UNIMPLEMENTED: function schemas_for: return type annotation has no Rust equivalent in v1 (code-harness/harness/tools.py:503:0)

// UNIMPLEMENTED: function `execute_tool` has unannotated parameter(s): args (code-harness/harness/tools.py:510:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut DENY_BASENAME_PATTERNS = vec![
            re.compile("^\\.env($|\\.)", re.I),
            re.compile(".*\\.(pem|key|p12|pfx)$", re.I),
            re.compile("^id_(rsa|dsa|ecdsa|ed25519)$", re.I),
            re.compile(".*credentials.*", re.I),
            re.compile(".*secret.*", re.I),
        ];
        let mut SCRUB_ENV_KEYS = std::collections::HashSet::from([
            "GH_TOKEN".to_string(),
            "GITHUB_TOKEN".to_string(),
            "DEEPAI_API_KEY".to_string(),
            "DEEPAI_CODE_API_KEY".to_string(),
            "AWS_ACCESS_KEY_ID".to_string(),
            "AWS_SECRET_ACCESS_KEY".to_string(),
            "OPENAI_API_KEY".to_string(),
            "ANTHROPIC_API_KEY".to_string(),
        ]);
        let mut SKIP_DIRS = std::collections::HashSet::from([
            ".git".to_string(),
            "node_modules".to_string(),
            ".ago-harness".to_string(),
            "__pycache__".to_string(),
            ".venv".to_string(),
            "venv".to_string(),
        ]);
        // UNIMPLEMENTED: annotated assignment `TOOL_SCHEMAS` has an unsupported type annotation (code-harness/harness/tools.py:461:0)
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
