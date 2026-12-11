//! 人狼の初心者ガイド（core/game/jinrou/jinrou_guide.py）と役職 ID のテスト。通信はしない。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import re (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_jinrou_guide.py:4:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_jinrou_guide.py:5:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_jinrou_guide.py:7:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_jinrou_guide.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_jinrou_guide.py:15:0)

// project import `core.game.jinrou.entry` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: function `view_text` has unannotated parameter(s): view (tests/test_jinrou_guide.py:20:0)

// UNIMPLEMENTED: function `interaction` has unannotated parameter(s): uid (tests/test_jinrou_guide.py:29:0)

// UNIMPLEMENTED: class RoleIdTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_jinrou_guide.py:35:0)

// UNIMPLEMENTED: class GuideTextTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_jinrou_guide.py:67:0)

// UNIMPLEMENTED: class RoleNoticeTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_guide.py:97:0)

// UNIMPLEMENTED: class PhaseButtonTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_guide.py:131:0)

// UNIMPLEMENTED: class YandereTeamTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_guide.py:174:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
        for p in (ROOT, __truediv((ROOT as f64), ("tests" as f64))) {
            if !sys.path.contains(&format!("{}", p)) {
                {
                    let _ = 0;
                    let _ = format!("{}", p);
                };
            }
        }
        let mut SLUG = re.compile("^[a-z0-9]+(?:-[a-z0-9]+)*$");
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
