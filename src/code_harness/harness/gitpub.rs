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
                let mut proc = subprocess.run(vec![
                    "git".to_string(),
                    "-C".to_string(),
                    d.to_string_lossy().into_owned(),
                    todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
                ]);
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
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((127, "git not found".to_string()));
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
                    } else if __xlate_exc_matches(&__exc, "subprocess.TimeoutExpired") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((124, "git command timed out".to_string()));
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
        out.strip()
    } else {
        ""
    }
}

pub struct LocalGitBackend {}
impl LocalGitBackend {
    pub fn push(&self, root: &PathBuf, message: Option<String>, repo: Option<String>) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut branch = _current_branch(d);
        if !(!(branch).is_empty()) {
            return "ERROR: not on a branch (detached HEAD); nothing to push".to_string();
        }
        let (mut code, mut status) = _git(
            d,
            vec!["status".to_string(), "--porcelain".to_string()],
            120,
        );
        let mut dirty = status
            .splitlines()
            .into_iter()
            .filter(|ln| ln.strip() && !ln.contains(&".ago-harness"))
            .map(|ln| ln)
            .collect::<Vec<_>>();
        let mut committed = "";
        if dirty {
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
                    if __v.is_some() {
                        __v
                    } else {
                        DEFAULT_MESSAGE
                    }
                },
            );
            if code != 0 {
                return format!("ERROR: commit failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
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
            return format!("ERROR: push failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
        format!("OK: pushed branch {} to origin{}", branch, committed)
    }
    pub fn pull_request(
        &self,
        root: &PathBuf,
        title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let mut d = _resolve_repo(std::path::PathBuf::from(root), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut pushed = self.push(root);
        if pushed.startswith("ERROR") {
            return pushed;
        }
        let mut branch = _current_branch(d);
        if !((title).is_some()) {
            let (_, mut subject) = _git(
                d,
                vec![
                    "log".to_string(),
                    "-1".to_string(),
                    "--pretty=%s".to_string(),
                ],
                15,
            );
            title = subject.strip() || !(DEFAULT_MESSAGE).is_empty();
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

// UNIMPLEMENTED: class GatewayGitBackend: field `base_url` has no usable type annotation (from the __init__ parameter) (code-harness/harness/gitpub.py:134:0)

fn main() {}
