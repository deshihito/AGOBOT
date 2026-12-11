//! CLI entry point for AGO CODE HARNESS.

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

// UNIMPLEMENTED: import `argparse` has no Rust mapping (code-harness/harness/cli.py:4:0)

// import json (mapped)

// import sys (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `agent` has unresolved symbol(s): AgentRunner (code-harness/harness/cli.py:9:0)

pub use crate::code_harness::harness::config::load_config;
pub use crate::code_harness::harness::config::save_config;

pub use crate::code_harness::harness::deepai::DeepAIError;
// UNIMPLEMENTED: project import `deepai` has unresolved symbol(s): DeepAIClient (code-harness/harness/cli.py:11:0)

// UNIMPLEMENTED: function `_cmd_models` has unannotated parameter(s): args (code-harness/harness/cli.py:14:0)

// UNIMPLEMENTED: function `_cmd_run` has unannotated parameter(s): args (code-harness/harness/cli.py:27:0)

// UNIMPLEMENTED: function `_cmd_sessions` has unannotated parameter(s): args (code-harness/harness/cli.py:64:0)

// UNIMPLEMENTED: function `_cmd_config` has unannotated parameter(s): args (code-harness/harness/cli.py:79:0)

// UNIMPLEMENTED: function `_cmd_ui` has unannotated parameter(s): args (code-harness/harness/cli.py:90:0)

// UNIMPLEMENTED: function `_cmd_web` has unannotated parameter(s): args (code-harness/harness/cli.py:97:0)

pub fn __py_main(argv: Option<Vec<String>>) -> i64 {
    let mut parser = argparse.ArgumentParser();
    parser.add_argument("--config");
    let mut sub = parser.add_subparsers();
    let mut p_run = sub.add_parser("run");
    p_run.add_argument("--config");
    p_run.add_argument("task");
    p_run.add_argument("--dir");
    p_run.add_argument("--profile");
    p_run.add_argument("--model");
    p_run.add_argument("--mode");
    p_run.add_argument("--max-steps");
    p_run.add_argument("--no-branch");
    p_run.add_argument("--session");
    p_run.add_argument("--resume");
    p_run.set_defaults();
    let mut p_models = sub.add_parser("models");
    p_models.set_defaults();
    let mut p_sessions = sub.add_parser("sessions");
    p_sessions.add_argument("--config");
    p_sessions.add_argument("--dir");
    p_sessions.set_defaults();
    let mut p_config = sub.add_parser("config");
    p_config.add_argument("--config");
    p_config.add_argument("config_cmd");
    p_config.set_defaults();
    let mut p_ui = sub.add_parser("ui");
    p_ui.add_argument("--config");
    p_ui.add_argument("--dir");
    p_ui.add_argument("--port");
    p_ui.set_defaults();
    let mut p_web = sub.add_parser("web");
    p_web.add_argument("--port");
    p_web.set_defaults();
    let mut args = parser.parse_args(argv);
    if __truthy(&getattr(args, "config_sub", ())) {
        args.config = args.config_sub;
    }
    args.func(args)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        __xlate_raise("SystemExit", format!("{}", __py_main(())));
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
