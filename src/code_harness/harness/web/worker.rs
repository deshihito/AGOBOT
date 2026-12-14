//! Worker entry point: runs one job in a separate process.
//!
//! The worker's environment contains no DeepAI key, no GitHub token and no
//! Discord secret. Model calls go through the gateway (per-run token);
//! all file/command tools run inside the job workspace under the harness
//! guard.
//!
//! Usage: python -m harness.web.worker <spec.json>
//! Spec: {task, profile_name, mode, workspace, config, gateway_url,
//!        gateway_token, log_path, result_path}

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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import sys (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `harness.agent` has no Rust mapping (code-harness/harness/web/worker.py:20:0)

// UNIMPLEMENTED: import `harness.config` has no Rust mapping (code-harness/harness/web/worker.py:21:0)

// UNIMPLEMENTED: import `harness.deepai` has no Rust mapping (code-harness/harness/web/worker.py:22:0)

pub fn __py_main(spec_path: String) -> i64 {
    let mut spec = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&std::path::PathBuf::from(spec_path)).unwrap(),
    )
    .unwrap();
    let mut log_path = std::path::PathBuf::from(
        (spec)
            .get("log_path")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log_path")))
            .clone(),
    );
    let mut result_path = std::path::PathBuf::from(
        (spec)
            .get("result_path")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "result_path")))
            .clone(),
    );
    {
        let __r = if true {
            std::fs::create_dir_all(
                &log_path
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            )
        } else {
            std::fs::create_dir(
                &log_path
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            )
        };
        match __r {
            Ok(()) => (),
            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        }
    };
    let mut _log = |line: String| {
        let mut fh = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .unwrap();
        {
            use std::io::Write;
            write!(fh, "{}", format!("{}{}", format!("{}", line), "\n")).unwrap();
        };
    };
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                let mut cfg = HarnessConfig.from_dict({
                    let __v = (__get(&spec, "config")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                });
                let mut profile = (cfg.profile({
                    let __v = (__get(&spec, "profile_name")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("main").to_string())
                    }
                }) || cfg.main);
                let mut client = GatewayClient(
                    (spec)
                        .get("gateway_url")
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", "gateway_url"))
                        })
                        .clone(),
                    (spec)
                        .get("gateway_token")
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", "gateway_token"))
                        })
                        .clone(),
                );
                let mut factory = || {
                    GatewayClient(
                        (spec)
                            .get("gateway_url")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "gateway_url"))
                            })
                            .clone(),
                        (spec)
                            .get("gateway_token")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "gateway_token"))
                            })
                            .clone(),
                    )
                };
                let mut runner = AgentRunner(
                    cfg,
                    (spec)
                        .get("workspace")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "workspace")))
                        .clone(),
                );
                let mut result = runner.run(
                    (spec)
                        .get("task")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "task")))
                        .clone(),
                    profile,
                );
                {
                    let __s = &serde_json::to_string(&result).unwrap();
                    std::fs::write(&result_path, __s).unwrap();
                    __s.chars().count() as i64
                };
                return Some(if result.get("status") == "completed" {
                    0
                } else {
                    3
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                let exc: String = __exc.msg.clone();
                                _log(format!("worker failed: {}: {}", "str".to_string(), exc));
                                {
                                    let __s = &serde_json::to_string(&serde_json::Value::Object(
                                        vec![
                                            (
                                                ("status").to_string(),
                                                serde_json::to_value(&("failed")).unwrap(),
                                            ),
                                            (
                                                ("error").to_string(),
                                                serde_json::to_value(
                                                    &(format!("{}: {}", "str".to_string(), exc)),
                                                )
                                                .unwrap(),
                                            ),
                                        ]
                                        .into_iter()
                                        .collect(),
                                    ))
                                    .unwrap();
                                    std::fs::write(&result_path, __s).unwrap();
                                    __s.chars().count() as i64
                                };
                                return Some(1);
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

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let _ = 0;
            let _ = __xlate_index(
                &(std::env::current_exe()
                    .unwrap()
                    .ancestors()
                    .skip(1)
                    .map(|__p| __p.to_path_buf())
                    .collect::<Vec<std::path::PathBuf>>()),
                2 as i64,
            )
            .to_string_lossy()
            .into_owned();
        };
        std::process::exit(
            (__py_main(__xlate_index(
                &(std::env::args().collect::<Vec<String>>()),
                1 as i64,
            ))) as i32,
        );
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
