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

use std::path::PathBuf;

use serde_json::Value;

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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}

#[derive(Clone, Debug)]
struct __XlateCompletedProcess {
    returncode: i64,
    stdout: String,
    stderr: String,
}
#[derive(Clone, Debug)]
struct __XlateCompletedProcessNone {
    returncode: i64,
    stdout: Option<String>,
    stderr: Option<String>,
}
fn __xlate_subprocess_io_err(__e: std::io::Error) -> ! {
    match __e.kind() {
        std::io::ErrorKind::NotFound => __xlate_raise("FileNotFoundError", __e.to_string()),
        std::io::ErrorKind::PermissionDenied => __xlate_raise("PermissionError", __e.to_string()),
        _ => __xlate_raise("OSError", __e.to_string()),
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run(
    __args: &[String],
    __capture: bool,
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcess {
    use std::io::{Read, Write};
    if __args.is_empty() {
        __xlate_raise("ValueError", "empty command".to_string());
    }
    let mut __cmd = std::process::Command::new(&__args[0]);
    __cmd.args(&__args[1..]);
    if let Some(__d) = __cwd {
        __cmd.current_dir(__d);
    }
    if let Some(__env) = __env {
        __cmd.env_clear();
        __cmd.envs(__env.iter());
    }
    if __input.is_some() {
        __cmd.stdin(std::process::Stdio::piped());
    }
    if __capture {
        __cmd.stdout(std::process::Stdio::piped());
        __cmd.stderr(std::process::Stdio::piped());
    }
    let mut __child = __cmd
        .spawn()
        .unwrap_or_else(|__e| __xlate_subprocess_io_err(__e));
    if let Some(__data) = __input {
        if let Some(mut __stdin) = __child.stdin.take() {
            let _ = __stdin.write_all(__data.as_bytes());
        }
    }
    // Drain pipes concurrently: waiting first would deadlock
    // once output exceeds the pipe buffer.
    let __out_thread = __child.stdout.take().map(|mut __so| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __so.read_to_end(&mut __buf);
            __buf
        })
    });
    let __err_thread = __child.stderr.take().map(|mut __se| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __se.read_to_end(&mut __buf);
            __buf
        })
    });
    let __deadline = __timeout
        .map(|__t| std::time::Instant::now() + std::time::Duration::from_secs_f64(__t.max(0.0)));
    let __status = loop {
        match __child.try_wait() {
            Ok(Some(__s)) => break __s,
            Ok(None) => {
                if let Some(__dl) = __deadline {
                    if std::time::Instant::now() >= __dl {
                        let _ = __child.kill();
                        let _ = __child.wait();
                        __xlate_raise(
                            "TimeoutExpired",
                            format!(
                                "Command '{}' timed out after {} seconds",
                                __args.join(" "),
                                __timeout.unwrap_or(0.0)
                            ),
                        );
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(__e) => __xlate_subprocess_io_err(__e),
        }
    };
    let __rc = __status.code().unwrap_or(-1) as i64;
    let __out = __out_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    let __err = __err_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    if __check && __rc != 0 {
        __xlate_raise(
            "CalledProcessError",
            format!("Command returned non-zero exit status {}", __rc),
        );
    }
    __XlateCompletedProcess {
        returncode: __rc,
        stdout: __out,
        stderr: __err,
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run_uncaptured(
    __args: &[String],
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcessNone {
    let __r = __xlate_subprocess_run(__args, false, __check, __cwd, __timeout, __env, __input);
    __XlateCompletedProcessNone {
        returncode: __r.returncode,
        stdout: None,
        stderr: None,
    }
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

// import os (mapped)

// import re (mapped)

// import secrets (mapped)

// import shutil (mapped)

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

pub use crate::code_harness::harness::deepai::DeepAIError;

pub use crate::code_harness::harness::web::gateway::ModelGateway;

pub use crate::code_harness::harness::web::pages::app_html;

pub use crate::code_harness::harness::web::store::Store;

pub fn __data_ROOT() -> &'static PathBuf {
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
    })
}

pub fn __data_SECRET_PATTERNS() -> &'static Vec<__XlatePattern> {
    static DATA: std::sync::OnceLock<Vec<__XlatePattern>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![__XlatePattern::new(&format!("(?i){}", "(api[_-]?key|secret|password|access[_-]?token)\\s*[:=]\\s*['\\\"][A-Za-z0-9_\\-]{16,}['\\\"]")), __XlatePattern::new(&"-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----"), __XlatePattern::new(&"\\bgh[pousr]_[A-Za-z0-9]{30,}\\b"), __XlatePattern::new(&"\\bsk-[A-Za-z0-9]{20,}\\b")])
}

// UNIMPLEMENTED: function `project_repos` has unannotated parameter(s): project (code-harness/harness/web/app.py:55:0)

// UNIMPLEMENTED: function `project_json` has unannotated parameter(s): project (code-harness/harness/web/app.py:68:0)

pub fn _env_int(name: String, default: i64) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some(__xlate_parse_int(&{
                    let __d = default.to_string();
                    std::env::var(&name).unwrap_or(__d)
                }));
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

pub fn _http_json(
    url: String,
    method: String,
    token: Option<String>,
    data: Option<Value>,
    form: Option<Value>,
    accept: String,
) -> (i64, Value) {
    let mut headers = serde_json::Value::Object(
        vec![
            (
                ("Accept").to_string(),
                serde_json::to_value(&(accept)).unwrap(),
            ),
            (
                ("User-Agent").to_string(),
                serde_json::to_value(&("AGO-CODE-HARNESS")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut body = ();
    if (token).is_some() {
        headers["Authorization"] = serde_json::to_value(&(format!("Bearer {}", token))).unwrap();
    }
    if data.is_some() {
        body = serde_json::to_string(&data).unwrap().as_bytes().to_vec();
        headers["Content-Type"] = serde_json::to_value(&("application/json")).unwrap();
    } else if form.is_some() {
        body = urllib.parse.urlencode(form).encode();
        headers["Content-Type"] =
            serde_json::to_value(&("application/x-www-form-urlencoded")).unwrap();
    }
    let mut req = urllib.request.Request(url);
    // UNIMPLEMENTED: except handler for unmodeled exception `urllib.error.HTTPError` is unsupported (inheritance hierarchy cannot be verified statically) (code-harness/harness/web/app.py:95:4)
    unreachable!();
}

pub fn _git(cwd: &PathBuf, args: Vec<String>, timeout: i64) -> (i64, String) {
    let mut proc = __xlate_subprocess_run(
        &vec![
            "git".to_string(),
            "-C".to_string(),
            cwd.to_string_lossy().into_owned(),
            todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        ],
        true,
        false,
        None,
        Some((timeout) as f64),
        None,
        None,
    );
    (
        proc.returncode,
        ({
            let __v = (proc.stdout).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }) + ({
            let __v = (proc.stderr).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }),
    )
}

// UNIMPLEMENTED: class WebApp: field `base_path` has no usable type annotation (from the __init__ parameter) (code-harness/harness/web/app.py:112:0)

// UNIMPLEMENTED: return type of `make_handler` cannot be determined uniquely from its return statements (code-harness/harness/web/app.py:486:0)

pub fn serve(port: i64) {
    let mut app = WebApp::new(port);
    threading.Thread().start();
    let mut server = ThreadingHTTPServer(("127.0.0.1", port), make_handler(app));
    println!(
        "AGO CODE HARNESS Web: http://127.0.0.1:{}{}/  (data: {})",
        port,
        app.base_path,
        app.data.display()
    );
    println!(
        "Discord login: {} / GitHub: {} / dev login: {} / fake model: {}",
        if (std::env::var(&"DISCORD_CLIENT_ID").ok()).is_some() {
            "configured"
        } else {
            "NOT configured"
        },
        if (std::env::var(&"GITHUB_CLIENT_ID").ok()).is_some() {
            "configured"
        } else {
            "NOT configured"
        },
        if app.dev_login { "ON" } else { "off" },
        if (std::env::var(&"AGO_HARNESS_FAKE_MODEL").ok()).is_some() {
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

fn main() {}
