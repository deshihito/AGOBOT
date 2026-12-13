//! Git publishing backends for the push_changes / create_pull_request tools.
//!
//! The agent holds PR authority (user decision 2026-11-30: a harness with
//! strong restrictions is one nobody uses). HOW the authority is exercised
//! depends on the deployment:
//!
//! - CLI: LocalGitBackend — the user's own git/gh credentials on their
//!   machine, exactly like the user running the commands themselves.
//! - Web: GatewayGitBackend — the worker asks the Web app server, which
//!   holds the user's GitHub OAuth token and performs the push / PR call.
//!   The token never enters the worker process or the model's environment.
//!
//! Both return result strings for the model ("OK: ..." / "ERROR: ...").

use std::path::PathBuf;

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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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

fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import subprocess (mapped)

// UNIMPLEMENTED: import `urllib.error` has no Rust mapping (code-harness/harness/gitpub.py:20:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/gitpub.py:21:0)

// import pathlib (mapped)

pub const GIT_IDENTITY: &[&str] = &[
    "-c",
    "user.email=harness@agobot.app",
    "-c",
    "user.name=AGO CODE HARNESS",
];

pub const DEFAULT_MESSAGE: &str = "AGO CODE HARNESS changes";

pub fn _git(d: &PathBuf, args: Vec<String>, timeout: i64) -> (i64, String) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<(i64, String)> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<(i64, String)> {
                let mut proc = __xlate_subprocess_run(
                    &{
                        let mut __star_3: Vec<String> = Vec::new();
                        __star_3.push("git".to_string());
                        __star_3.push("-C".to_string());
                        __star_3.push(d.to_string_lossy().into_owned());
                        __star_3.extend(args.iter().cloned());
                        __star_3
                    },
                    true,
                    false,
                    None,
                    Some((timeout) as f64),
                    None,
                    None,
                );
                return Some((
                    proc.returncode,
                    format!("{}{}", proc.stdout, proc.stderr).trim().to_string(),
                ));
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
                    if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((127, ("git not found").to_string()));
                                None
                            },
                        ));
                        match __h_res_4 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else if __xlate_exc_matches(&__exc, "subprocess.TimeoutExpired") {
                        let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((124, ("git command timed out").to_string()));
                                None
                            },
                        ));
                        match __h_res_5 {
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

pub fn _is_repo(d: &PathBuf) -> bool {
    let (mut code, _) = _git(
        d,
        vec!["rev-parse".to_string(), "--git-dir".to_string()],
        15,
    );
    code == 0
}

// UNIMPLEMENTED: function _resolve_repo: return type annotation has no Rust equivalent in v1 (code-harness/harness/gitpub.py:45:0)

pub fn _current_branch(d: &PathBuf) -> String {
    let (mut code, mut out) = _git(
        d,
        vec!["branch".to_string(), "--show-current".to_string()],
        15,
    );
    if code == 0 {
        out.trim().to_string()
    } else {
        "".to_string()
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct LocalGitBackend {}
impl LocalGitBackend {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn push(&self, root: &PathBuf, message: Option<String>, repo: Option<String>) -> String {
        let mut d = _resolve_repo(&(std::path::PathBuf::from(root)), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut branch = _current_branch(d);
        if !(!(branch).is_empty()) {
            return ("ERROR: not on a branch (detached HEAD); nothing to push").to_string();
        }
        let (mut code, mut status) = _git(
            d,
            vec!["status".to_string(), "--porcelain".to_string()],
            120,
        );
        let mut dirty = __xlate_splitlines(&status)
            .iter()
            .filter(|ln| {
                __truthy(
                    &({
                        let __v = ((**ln).trim().to_string()).clone();
                        if !(__v).is_empty() {
                            serde_json::to_value(&(!(**ln).contains(".ago-harness"))).unwrap()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            })
            .map(|ln| (*ln).clone())
            .collect::<Vec<_>>();
        let mut committed = "";
        if !(dirty).is_empty() {
            _git(
                d,
                vec![
                    "add".to_string(),
                    "-A".to_string(),
                    "--".to_string(),
                    ".".to_string(),
                    ":(exclude).ago-harness".to_string(),
                ],
                120,
            );
            let (mut code, mut out) = _git(
                d,
                todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
                "commit",
                "-q",
                "-m",
                {
                    let __v = (message).clone();
                    if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        __v.unwrap()
                    } else {
                        DEFAULT_MESSAGE.to_string()
                    }
                },
            );
            if code != 0 {
                return format!(
                    "ERROR: commit failed: {}",
                    __xlate_slice_str(&out, None, Some(300 as i64), None)
                );
            }
            committed = " (committed pending changes first)";
        }
        let (mut code, mut out) = _git(
            d,
            vec![
                "push".to_string(),
                "origin".to_string(),
                format!("HEAD:refs/heads/{}", branch),
            ],
            120,
        );
        if code != 0 {
            return format!(
                "ERROR: push failed: {}",
                __xlate_slice_str(&out, None, Some(300 as i64), None)
            );
        }
        format!("OK: pushed branch {} to origin{}", branch, committed)
    }
    pub fn pull_request(
        &self,
        root: &PathBuf,
        mut title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let mut d = _resolve_repo(&(std::path::PathBuf::from(root)), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut pushed = self.push(root, { None }, repo);
        if pushed.starts_with(&"ERROR") {
            return pushed;
        }
        let mut branch = _current_branch(d);
        if !((title).as_ref().is_some_and(|__x| !__x.is_empty())) {
            let (_, mut subject) = _git(
                d,
                vec![
                    "log".to_string(),
                    "-1".to_string(),
                    "--pretty=%s".to_string(),
                ],
                15,
            );
            title = Some({
                let __v = (subject.trim().to_string()).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    DEFAULT_MESSAGE.to_string()
                }
            });
        }
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (proc) escape into enclosing scope (code-harness/harness/gitpub.py:116:8)
        let mut out = proc.stdout + proc.stderr.strip();
        if proc.returncode != 0 {
            return format!("ERROR: gh pr create failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
        let mut url = out
            .splitlines()
            .into_iter()
            .filter(|ln| ln.strip().startswith("http"))
            .map(|ln| ln.strip())
            .into_iter()
            .next()
            .unwrap_or("");
        format!("OK: pull request created: {}", url || todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct GatewayGitBackend {
    pub base_url: String,
    pub token: String,
    pub timeout: f64,
}
impl GatewayGitBackend {
    pub fn __xlate_placeholder() -> Self {
        Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
        }
    }
    pub fn new(base_url: String, token: String, timeout: f64) -> Self {
        let mut __this = Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
        };
        __this.base_url = {
            let __chars = "/";
            base_url
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        };
        __this.token = token;
        __this.timeout = timeout;
        __this
    }
    pub fn _post(&mut self, path: String, payload: &Value) -> (i64, Value) {
        let mut req = urllib.request.Request(format!("{}{}", self.base_url, path));
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<(i64, Value)> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<(i64, Value)> {
                    // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/gitpub.py:154:12)
                    None
                },
            ));
            match __try_res_6 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_7 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<(i64, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    let mut raw = exc.read().decode("utf-8");
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_11: Option<(i64, Value)> = None;
                                        let mut __try_pend_12: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_10 =
                                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                                || -> Option<(i64, Value)> {
                                                    return Some((
                                                        exc.code,
                                                        serde_json::from_str::<serde_json::Value>(
                                                            &raw || !("{}").is_empty(),
                                                        )
                                                        .unwrap(),
                                                    ));
                                                    None
                                                },
                                            ));
                                        match __try_res_10 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_11 = __r;
                                                } else {
                                                }
                                            }
                                            Err(__payload) => {
                                                if let Some(__exc) =
                                                    __payload.downcast_ref::<__XlateExc>()
                                                {
                                                    let __exc = __exc.clone();
                                                    if __xlate_exc_matches(
                                                        &__exc,
                                                        "json.JSONDecodeError",
                                                    ) {
                                                        let __h_res_13 = std::panic::catch_unwind(
                                                            std::panic::AssertUnwindSafe(
                                                                || -> Option<(i64, Value)> {
                                                                    return Some((exc.code, serde_json::Value::Object(vec![(("error").to_string(), { let _ = (todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")); serde_json::Value::Null })].into_iter().collect())));
                                                                    None
                                                                },
                                                            ),
                                                        );
                                                        match __h_res_13 {
                                                            Ok(__hr) => {
                                                                __try_ret_11 = __hr;
                                                            }
                                                            Err(__hp) => {
                                                                __try_pend_12 = Some(__hp);
                                                            }
                                                        }
                                                    } else {
                                                        __try_pend_12 = Some(__payload);
                                                    }
                                                } else {
                                                    __try_pend_12 = Some(__payload);
                                                }
                                            }
                                        }
                                        if let Some(__p) = __try_pend_12 {
                                            std::panic::resume_unwind(__p);
                                        }
                                        if let Some(__v) = __try_ret_11 {
                                            return Some(__v);
                                        }
                                    }
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_14 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    return Some((
                                        0,
                                        serde_json::Value::Object(
                                            vec![(
                                                ("error").to_string(),
                                                serde_json::to_value(
                                                    &(format!(
                                                        "git gateway unreachable: {}: {}",
                                                        "str".to_string(),
                                                        exc
                                                    )),
                                                )
                                                .unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_14 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_8 = Some(__payload);
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_8 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_7 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn push(
        &mut self,
        root: &PathBuf,
        message: Option<String>,
        repo: Option<String>,
    ) -> String {
        let (mut code, mut body) = self._post(
            "/internal/git/push".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("message").to_string(),
                        serde_json::to_value(&(message)).unwrap(),
                    ),
                    (("repo").to_string(), serde_json::to_value(&(repo)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        );
        if code != 200 {
            return format!(
                "ERROR: {}",
                __str_of(&{
                    let __v = (__get(&body, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(format!("push failed (HTTP {})", code))).unwrap()
                    }
                })
            );
        }
        format!(
            "OK: pushed branch {} ({})",
            __str_of(&__get(&body, "branch")),
            {
                let __v = (__get(&body, "pushed")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Array(vec![])
                }
            }
            .join(", ")
        )
    }
    pub fn pull_request(
        &mut self,
        root: &PathBuf,
        title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let (mut code, mut resp) = self._post(
            "/internal/git/pull-request".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("title").to_string(),
                        serde_json::to_value(&(title)).unwrap(),
                    ),
                    (("body").to_string(), serde_json::to_value(&(body)).unwrap()),
                    (("repo").to_string(), serde_json::to_value(&(repo)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        );
        if code != 200 {
            return format!(
                "ERROR: {}",
                __str_of(&{
                    let __v = (__get(&resp, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(format!("PR creation failed (HTTP {})", code)))
                            .unwrap()
                    }
                })
            );
        }
        let mut urls = {
            let __v = (__get(&resp, "pr_urls")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Array(vec![])
            }
        };
        format!("{}{}", "OK: pull request created: ", {
            let __v = (urls.join(", ")).clone();
            if !(__v).is_empty() {
                __v
            } else {
                ("(no url returned)").to_string()
            }
        })
    }
}

fn main() {}
