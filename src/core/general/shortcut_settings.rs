//! ユーザーごとのメッセージショートカット設定。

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

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/general/shortcut_settings.py:4:0)

// import re (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

pub const SECTION: &str = "message_shortcuts";

pub const MAX_SHORTCUTS: i64 = 10;

// UNIMPLEMENTED: function `_all` has unannotated parameter(s): store (core/general/shortcut_settings.py:15:0)

// UNIMPLEMENTED: function `for_user` has unannotated parameter(s): store (core/general/shortcut_settings.py:21:0)

// UNIMPLEMENTED: function `effective_params` has unannotated parameter(s): item (core/general/shortcut_settings.py:25:0)

// UNIMPLEMENTED: function `_validate_params` has unannotated parameter(s): action, params (core/general/shortcut_settings.py:43:0)

pub fn validate_trigger(trigger: String) -> String {
    trigger = format!("{}", {
        let __v = (trigger).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    })
    .trim()
    .to_string()
    .split_whitespace()
    .map(|__s| __s.to_string())
    .collect::<Vec<String>>()
    .join(" ");
    if !(_TRIGGER_RE.fullmatch(trigger)) {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                "トリガーは空白を含まない1〜80文字で指定してください。"
            ),
        );
    }
    trigger
}

// UNIMPLEMENTED: function `add` has unannotated parameter(s): store, action, params (core/general/shortcut_settings.py:67:0)

// UNIMPLEMENTED: function `update` has unannotated parameter(s): store, action, params (core/general/shortcut_settings.py:86:0)

// UNIMPLEMENTED: function `remove` has unannotated parameter(s): store (core/general/shortcut_settings.py:113:0)

// UNIMPLEMENTED: function `matching` has unannotated parameter(s): store (core/general/shortcut_settings.py:122:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _TRIGGER_RE = re.compile("^\\S{1,80}$");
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
