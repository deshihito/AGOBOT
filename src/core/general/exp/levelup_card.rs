//! レベルアップカードのテーマと、ユーザーごとのカード設定。
//!
//! テーマは render_levelup_card (cogs/general.py) の配色パレット。
//! ユーザー設定は ai_preferences と同じ KVStore 方式で永続化する。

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

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/exp/levelup_card.py:10:0)

pub const DEFAULT_THEME: &str = "default";

// UNIMPLEMENTED: function palette: return type annotation has no Rust equivalent in v1 (core/general/exp/levelup_card.py:50:0)

pub fn theme_label(theme: Option<String>) -> String {
    palette(theme)["label"]
}

pub fn next_theme(current: Option<String>) -> String {
    let mut keys = THEMES.into_iter().collect::<Vec<_>>();
    if !keys.contains(&current) {
        return if ((keys).len() as i64) > 1 {
            keys[1 as usize]
        } else {
            DEFAULT_THEME
        };
    }
    keys[__pymod(keys.index(current) + 1, ((keys).len() as i64))]
}

pub fn get_theme(user_id: i64) -> String {
    let mut value = _store.load_local().get(format!("{}", user_id));
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        let mut theme = value.get("theme");
        if THEMES.contains(&theme) {
            return theme;
        }
    }
    DEFAULT_THEME.to_string()
}

pub async fn set_theme(user_id: i64, theme: String) -> String {
    if !THEMES.contains(&theme) {
        theme = DEFAULT_THEME;
    }
    if theme.as_str() == DEFAULT_THEME {
        (_store.delete(format!("{}", user_id))).await;
    } else {
        (_store.set(
            format!("{}", user_id),
            HashMap::from([("theme".to_string(), theme)]),
        ))
        .await;
    }
    theme
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/exp/levelup_card.py:84:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _store = KVStore("levelup_card_prefs");
        // UNIMPLEMENTED: annotated assignment `THEMES` has an unsupported type annotation (core/general/exp/levelup_card.py:15:0)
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
