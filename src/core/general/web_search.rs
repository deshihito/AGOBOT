//! DuckDuckGo検索とHTML本文抽出を行う読み取り専用Web検索。

use std::collections::HashMap;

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `base64` has no Rust mapping (core/general/web_search.py:5:0)

// UNIMPLEMENTED: import `ipaddress` has no Rust mapping (core/general/web_search.py:6:0)

// import re (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (core/general/web_search.py:8:0)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/general/web_search.py:10:0)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/web_search.py:12:0)

// UNIMPLEMENTED: import `aiohttp.abc` has no Rust mapping (core/general/web_search.py:13:0)

// UNIMPLEMENTED: import `aiohttp.resolver` has no Rust mapping (core/general/web_search.py:14:0)

// UNIMPLEMENTED: import `bs4` has no Rust mapping (core/general/web_search.py:15:0)

pub const USER_AGENT: &str = "AGOBOT/1.0 (web-search)";

pub const MAX_QUERY_LENGTH: i64 = 300;

pub const MAX_PAGE_CHARS: i64 = 7000;

pub const MAX_REDIRECTS: i64 = 5;

pub const MAX_BODY_BYTES: i64 = 2000000;

// UNIMPLEMENTED: class WebSearchError: inheritance from RuntimeError is not supported in v1 (core/general/web_search.py:27:0)

pub fn _is_public_ip(address: String) -> bool {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (ip) escape into enclosing scope (core/general/web_search.py:32:4)
    !(ip.is_private || ip.is_loopback || ip.is_link_local || ip.is_reserved)
}

pub fn _is_public_url(url: String) -> bool {
    let mut parsed = urlparse(url);
    if !todo!("UNIMPLEMENTED: expression Set is not supported in v1").contains(&parsed.scheme)
        || !(parsed.hostname)
    {
        return false;
    }
    if parsed.username || parsed.password {
        return false;
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (port) escape into enclosing scope (core/general/web_search.py:45:4)
    if !ALLOWED_PORTS.contains(&port) {
        return false;
    }
    let mut hostname = parsed.hostname.lower().rstrip(".");
    if todo!("UNIMPLEMENTED: expression Set is not supported in v1").contains(&hostname)
        || hostname.endswith(".local")
    {
        return false;
    }
    // UNIMPLEMENTED: except handler for unmodeled exception `socket.gaierror` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/web_search.py:54:4)
    addresses && addresses.into_iter().all(|address| _is_public_ip(*address))
}

// UNIMPLEMENTED: class PublicResolver: inheritance from AbstractResolver is not supported in v1 (core/general/web_search.py:61:0)

// UNIMPLEMENTED: function _safe_session: return type annotation has no Rust equivalent in v1 (core/general/web_search.py:77:0)

pub fn _unwrap_result_url(href: String, base_url: String) -> String {
    let mut absolute = urljoin(base_url, href);
    let mut parsed = urlparse(absolute);
    let mut query = parse_qs(parsed.query);
    if query.get("uddg") {
        return unquote(query["uddg"][0 as usize]);
    }
    let mut encoded = query.get("u", vec!["".to_string()])[0 as usize];
    if encoded.startswith("a1") {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<String> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<String> {
                    let mut padded = todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type") + "=" * __pymod(-(todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type").len() as i64), 4);
                    let mut decoded = base64.urlsafe_b64decode(padded).decode("utf-8");
                    if decoded.startswith(("http://", "https://")) {
                        return Some(decoded);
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
                        if __xlate_exc_matches(&__exc, "ValueError|UnicodeError") {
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
    }
    absolute
}

// UNIMPLEMENTED: function `_fetch_html` has unannotated parameter(s): session (core/general/web_search.py:103:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/web_search.py:149:0)

pub fn _extract_text(html: String) -> (String, String) {
    let mut soup = BeautifulSoup(html, "html.parser");
    let mut title = if soup.title {
        soup.title.get_text(" ")
    } else {
        ""
    };
    for tag in soup(vec![
        "script".to_string(),
        "style".to_string(),
        "noscript".to_string(),
        "nav".to_string(),
        "footer".to_string(),
        "header".to_string(),
        "aside".to_string(),
        "form".to_string(),
    ]) {
        tag.decompose();
    }
    let mut main = soup.find("main") || soup.find("article") || soup.body || soup;
    let mut text = regex::Regex::new(&"\\s+")
        .unwrap()
        .replace_all(&main.get_text(" "), " ".as_str())
        .into_owned();
    (
        title[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")],
        __xlate_str_index(
            &text,
            todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
        ),
    )
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/web_search.py:210:0)

pub fn compact_documents(documents: Vec<HashMap<String, String>>) -> String {
    let mut blocks: Vec<String> = Vec::new();
    for (index, document) in documents
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x))
    {
        blocks.push(format!(
            "[Source {}] {}\nURL: {}\n本文: {}",
            index,
            document.get(&"title").cloned().unwrap_or(""),
            document.get(&"url").cloned().unwrap_or(""),
            if document.get("content") || document.get(&"snippet").cloned().unwrap_or("") {
                "True"
            } else {
                "False"
            }
        ));
    }
    __xlate_str_index(
        &blocks.join("\n\n"),
        todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
    )
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut TIMEOUT = aiohttp.ClientTimeout();
        let mut BODY_CHUNK_SIZE = 64 * 1024;
        let mut ALLOWED_PORTS = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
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
