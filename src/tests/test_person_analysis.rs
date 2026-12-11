//! 人物分析（交流グラフ）の収集・計算・描画・登録のテスト。
//!
//! 収集は本文を見ず、返信先とメンション先の関係だけを数えること、
//! OFF ギルド・Bot・DM・webhook を記録しないことを固定する。
//! 計算は既知の小グラフ（スター／パス／2成分）で順序を固定する。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_person_analysis.py:11:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_person_analysis.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_person_analysis.py:20:0)

// project import `core.support.person_analysis` resolved via crate::

// project import `core.support.person_analysis` resolved via crate::

// UNIMPLEMENTED: project import `core.support.person_analysis.cog` has unresolved symbol(s): PersonAnalysisCog, PersonAnalysisView, message_targets (tests/test_person_analysis.py:24:0)

// UNIMPLEMENTED: function `make_user` has unannotated parameter(s): user_id, bot (tests/test_person_analysis.py:33:0)

// UNIMPLEMENTED: function `make_message` has unannotated parameter(s): guild_id, author_id, author_bot, webhook_id, msg_type, reply_author, mentions, created_at (tests/test_person_analysis.py:37:0)

// UNIMPLEMENTED: class MessageTargetsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:56:0)

// UNIMPLEMENTED: class StoreRecordTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:84:0)

// UNIMPLEMENTED: class _FakeSettingsStore: field `_enabled` has no usable type annotation (from the __init__ parameter) (tests/test_person_analysis.py:122:0)

// UNIMPLEMENTED: class ListenerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:133:0)

// UNIMPLEMENTED: class MetricsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:167:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:223:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:250:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:278:0)

// UNIMPLEMENTED: class ViewTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:314:0)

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
        if !sys.path.contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        let mut UTC_10AM = datetime(2026, 11, 9, 10, 0);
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
