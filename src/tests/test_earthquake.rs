//! 地震情報フィードのテスト。
//!
//! フィクスチャは P2P地震情報 API v2（codes=551）の実レスポンス形状に
//! 基づく。静的サンプルは 2026/11/10 06:16 橘湾の地震（DetailScale、
//! 実 API から取得した実データの一部）を使う。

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

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_earthquake.py:12:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_earthquake.py:15:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_earthquake.py:21:0)

// project import `core.support` resolved via crate::

// project import `core.support.earthquake` resolved via crate::

// project import `core.support.earthquake` resolved via crate::

// UNIMPLEMENTED: project import `core.support.earthquake.cog` has unresolved symbol(s): EarthquakeCog (tests/test_earthquake.py:26:0)

// UNIMPLEMENTED: function `_fmt` has unannotated parameter(s): dt (tests/test_earthquake.py:31:0)

// UNIMPLEMENTED: function `make_report` has unannotated parameter(s): occurred, issued, name, magnitude, depth, max_scale, tsunami, points, code (tests/test_earthquake.py:35:0)

pub const REAL_DETAIL_SCALE: &[(&str, i64)] = &[
    ("code", 551),
    ("id", "6af238e5e88ee598246bf4a0"),
    (
        "issue",
        &[
            ("correct", "None"),
            ("source", "気象庁"),
            ("time", "2026/11/10 06:19:32"),
            ("type", "DetailScale"),
        ],
    ),
    (
        "earthquake",
        &[
            ("time", "2026/11/10 06:16:00"),
            (
                "hypocenter",
                &[
                    ("depth", 10),
                    ("latitude", 32.7),
                    ("longitude", 130.1),
                    ("magnitude", 3.3),
                    ("name", "橘湾"),
                ],
            ),
            ("maxScale", 20),
            ("domesticTsunami", "None"),
            ("foreignTsunami", "Unknown"),
        ],
    ),
    (
        "points",
        &[
            &[
                ("addr", "長崎市元町"),
                ("isArea", false),
                ("pref", "長崎県"),
                ("scale", 20),
            ],
            &[
                ("addr", "諫早市東小路町"),
                ("isArea", false),
                ("pref", "長崎県"),
                ("scale", 20),
            ],
            &[
                ("addr", "長崎市南山手"),
                ("isArea", false),
                ("pref", "長崎県"),
                ("scale", 10),
            ],
        ],
    ),
    ("time", "2026/11/10 06:19:33.299"),
];

// UNIMPLEMENTED: class ParseTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:85:0)

// UNIMPLEMENTED: class ScaleAndTsunamiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:124:0)

// UNIMPLEMENTED: class PlanPostsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:144:0)

// UNIMPLEMENTED: class GroupPointsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:205:0)

// UNIMPLEMENTED: class SettingsStoreTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:229:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_earthquake.py:266:0)

pub struct FakeSettingsStore {}
impl FakeSettingsStore {
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_earthquake.py:304:8)
        Self {}
    }
    pub async fn ensure_loaded(&self) {
        ()
    }
    // UNIMPLEMENTED: function `get` has unannotated parameter(s): guild_id, section (tests/test_earthquake.py:309:4)
    // UNIMPLEMENTED: function `all_sections` has unannotated parameter(s): section (tests/test_earthquake.py:312:4)
    // UNIMPLEMENTED: function `update` has unannotated parameter(s): guild_id, section (tests/test_earthquake.py:317:4)
}

// UNIMPLEMENTED: class CogPollTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_earthquake.py:328:0)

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
        let mut JST = feed.JST;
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
