//! ショートカット v2（params プリセット）のテスト。
//!
//! - core/shortcuts の v2 保存と旧形式（action.options）との互換
//! - params の ParamSpec 検証（正常系・未知キー・型違い・範囲外・choices 外）
//! - レジストリの vc ParamSpec が dispatch_voice_action の実在引数と一致すること
//! - GeneralCog.execute_shortcut が vc にはフィルタ済み params を、game には
//!   params（旧 options と等価）を渡し、general / support は従来どおり呼ぶこと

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

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_shortcut_params.py:10:0)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_shortcut_params.py:13:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_shortcut_params.py:15:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): GeneralCog (tests/test_shortcut_params.py:21:0)

// project import `core.general` resolved via crate::

// project import `core.general` resolved via crate::

pub use crate::core::general::action_registry::ParamSpec;

pub struct MemoryStore {
    pub data: Value,
}
impl MemoryStore {
    pub fn new() -> Self {
        Self {
            data: serde_json::json!({}),
        }
    }
    // UNIMPLEMENTED: function `get` has unannotated parameter(s): guild_id, section (tests/test_shortcut_params.py:31:4)
    // UNIMPLEMENTED: function `update` has unannotated parameter(s): guild_id, section (tests/test_shortcut_params.py:34:4)
    pub async fn ensure_loaded(&self) {
        ()
    }
}

// UNIMPLEMENTED: class ShortcutStorageV2Test: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_shortcut_params.py:41:0)

// UNIMPLEMENTED: class EffectiveParamsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:96:0)

// UNIMPLEMENTED: class ValidateParamsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:115:0)

// UNIMPLEMENTED: class VcParamSpecConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:152:0)

// UNIMPLEMENTED: function `_message` has unannotated parameter(s): user_id (tests/test_shortcut_params.py:203:0)

// UNIMPLEMENTED: function `_cog` has unannotated parameter(s): cogs_by_name (tests/test_shortcut_params.py:213:0)

// UNIMPLEMENTED: class ExecuteShortcutParamsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_shortcut_params.py:221:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        );
        if !Vec::<String>::new().contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        unittest.main();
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
