//! グローバルVC 常設ルームとテーマ（日替わり自動テーマ）のテスト。Discord には接続しない。
//!
//! - core/vc/globalvc/themes.py: ルーム名と日付から決まる決定的なテーマ割り当て
//! - core/vc/globalvc/rooms.py: permanent / theme / theme_auto の永続化（旧形式との互換）
//!   と rotate_room_themes の対象範囲（自動テーマの常設ルームだけが回る）

use std::collections::HashMap;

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

// import datetime (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_gvc_room_themes.py:13:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_gvc_room_themes.py:14:0)

// import pathlib (mapped)

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

pub use crate::core::vc::globalvc::manage::ManageMixin;

pub use crate::core::vc::globalvc::rooms::RoomConfig;

// UNIMPLEMENTED: class ThemeForTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_themes.py:35:0)

// UNIMPLEMENTED: class RoomPersistenceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_themes.py:55:0)

// UNIMPLEMENTED: class RotateRoomThemesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_themes.py:89:0)

pub const ADMIN_ID: i64 = 999;

// UNIMPLEMENTED: class FakeBot: field `_admin_ids` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_room_themes.py:129:0)

// UNIMPLEMENTED: class FakeResponder: field `user` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_room_themes.py:137:0)

// UNIMPLEMENTED: class AdminGateTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_themes.py:153:0)

// UNIMPLEMENTED: class AdminDeleteTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_themes.py:227:0)

// UNIMPLEMENTED: class ThemePoolExpansionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_themes.py:283:0)

// UNIMPLEMENTED: class GvcPermCommandTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_themes.py:294:0)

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
        for (_name, _value) in HashMap::from([
            ("BOT_API_BASE_URL".to_string(), "http://127.0.0.1:8787"),
            ("BOT_API_KEY".to_string(), "dummy-key"),
        ])
        .as_object()
        .unwrap()
        .iter()
        {
            {
                let __k = _name.to_string();
                let __d = _value.to_string();
                match std::env::var(&__k) {
                    Ok(__v) => __v,
                    Err(_) => {
                        std::env::set_var(&__k, &__d);
                        __d
                    }
                }
            };
        }
        let mut JST = themes.JST;
        let mut DAY1 = datetime.datetime(2026, 11, 8, 12, 0);
        let mut DAY2 = datetime.datetime(2026, 11, 9, 12, 0);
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
