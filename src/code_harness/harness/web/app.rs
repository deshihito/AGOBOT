//! AGO CODE HARNESS Web app (DESIGN.md §1.6).
//!
//! - Discord login is required. GitHub is connected per user (connector
//!   style): the harness only ever acts with the user's own connection.
//! - Jobs run in worker subprocesses whose environment holds no DeepAI key,
//!   no GitHub token and no Discord secret. Model calls go through the
//!   model gateway (per-run token, free-only enforced server-side).
//! - Shipping (branch push + PR) happens in the gate, server-side, only
//!   when the user approves from the run page.
//!
//! Configuration via environment:
//!   AGO_WEB_DATA            data directory (default ./web-data)
//!   AGO_WEB_BASE_URL        public base URL for OAuth callbacks
//!   DISCORD_CLIENT_ID / DISCORD_CLIENT_SECRET
//!   GITHUB_CLIENT_ID / GITHUB_CLIENT_SECRET
//!   AGO_HARNESS_DEV_LOGIN=1 enable /auth/dev (testing only, never in prod)
//!   AGO_WEB_MAX_CONCURRENT  global running jobs (default 10)
//!   AGO_WEB_PER_USER        running jobs per user (default 3)
//!   AGO_WEB_DAILY_TASKS     jobs per user per day (default 20)
//!   AGO_HARNESS_FAKE_MODEL=1 scripted fake model (tests)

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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (code-harness/harness/web/app.py:27:0)

// UNIMPLEMENTED: import `shutil` has no Rust mapping (code-harness/harness/web/app.py:28:0)

// import subprocess (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (code-harness/harness/web/app.py:33:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/web/app.py:34:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `http.server` has no Rust mapping (code-harness/harness/web/app.py:36:0)

// import pathlib (mapped)

pub use crate::code_harness::harness::agent::child_repos;

pub use crate::code_harness::harness::config::load_config;
pub use crate::code_harness::harness::config::save_config;
pub use crate::code_harness::harness::config::HarnessConfig;

// UNIMPLEMENTED: project import `deepai` has unresolved symbol(s): DeepAIError (code-harness/harness/web/app.py:41:0)

// UNIMPLEMENTED: project import `gateway` has unresolved symbol(s): ModelGateway (code-harness/harness/web/app.py:42:0)

pub use crate::code_harness::harness::web::pages::app_html;

// UNIMPLEMENTED: project import `store` has unresolved symbol(s): Store (code-harness/harness/web/app.py:44:0)

// UNIMPLEMENTED: function `project_repos` has unannotated parameter(s): project (code-harness/harness/web/app.py:55:0)

// UNIMPLEMENTED: function `project_json` has unannotated parameter(s): project (code-harness/harness/web/app.py:68:0)

pub fn _env_int(name: String, default: i64) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some(
                    ({
                        let __d = default.to_string();
                        std::env::var(&name).unwrap_or(__d)
                    } as i64),
                );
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
                    if __xlate_exc_matches(&__exc, "ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(default);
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

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (code-harness/harness/web/app.py:81:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (code-harness/harness/web/app.py:106:0)

// UNIMPLEMENTED: class WebApp: field `data` has no usable type annotation (from the __init__ parameter) (code-harness/harness/web/app.py:112:0)

// UNIMPLEMENTED: return type of `make_handler` cannot be determined uniquely from its return statements (code-harness/harness/web/app.py:486:0)

pub fn serve(port: i64) {
    let mut app = WebApp::new(port);
    threading.Thread().start();
    let mut server = ThreadingHTTPServer(("127.0.0.1", port), make_handler(app));
    println!(
        "AGO CODE HARNESS Web: http://127.0.0.1:{}{}/  (data: {})",
        port, app.base_path, app.data
    );
    println!(
        "Discord login: {} / GitHub: {} / dev login: {} / fake model: {}",
        if std::env::var(&"DISCORD_CLIENT_ID").ok() {
            "configured"
        } else {
            "NOT configured"
        },
        if std::env::var(&"GITHUB_CLIENT_ID").ok() {
            "configured"
        } else {
            "NOT configured"
        },
        if app.dev_login { "ON" } else { "off" },
        if std::env::var(&"AGO_HARNESS_FAKE_MODEL").ok() {
            "ON"
        } else {
            "off"
        }
    );
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                server.serve_forever();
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
                    if __xlate_exc_matches(&__exc, "KeyboardInterrupt") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                app._stop = true;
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
            return;
        }
    }
}

// UNIMPLEMENTED: function `_create_project_impl` has unannotated parameter(s): user, body (code-harness/harness/web/app.py:817:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::env::current_exe().unwrap().parents[2 as usize];
        let mut SECRET_PATTERNS = vec![re.compile("(api[_-]?key|secret|password|access[_-]?token)\\s*[:=]\\s*['\\\"][A-Za-z0-9_\\-]{16,}['\\\"]", re.I), re.compile("-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----"), re.compile("\\bgh[pousr]_[A-Za-z0-9]{30,}\\b"), re.compile("\\bsk-[A-Za-z0-9]{20,}\\b")];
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
