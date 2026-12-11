//! 植物栽培（core/general/garden）のテスト。
//!
//! - 成長計算（段階遷移・水やりブーストとクールダウン・木の実の周期・
//!   盆栽の樹形値と帯）が時刻注入で決定的に検証できること
//! - ストアの永続化（保存→再読込）と鉢数上限・記録の集計
//! - パネルの分岐（空き鉢／育成中／成熟でボタンが変わること）
//! - レジストリへの登録（general:garden）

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

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_garden.py:13:0)

// import pathlib (mapped)

// project import `core.general.garden` resolved via crate::

// UNIMPLEMENTED: project import `core.general.garden.render` has unresolved symbol(s): render_garden_png (tests/test_garden.py:21:0)

pub const T0: i64 = 1700000000;

pub const HOUR: i64 = 3600;

pub fn __data_DAY() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 24 * HOUR)
}

// UNIMPLEMENTED: class GrowthStageTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:28:0)

// UNIMPLEMENTED: class WaterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:48:0)

// UNIMPLEMENTED: class TreeFruitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:69:0)

// UNIMPLEMENTED: class BonsaiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:99:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:142:0)

// UNIMPLEMENTED: class _StubCog: field `store` has no usable type annotation (from the __init__ parameter) (tests/test_garden.py:195:0)

// UNIMPLEMENTED: class PanelBranchTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:200:0)

pub fn _now_seconds() -> i64 {
    // import time (mapped)
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64() as i64)
}

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:245:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_garden.py:264:0)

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
