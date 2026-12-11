//! DB系障害（2026-11-08）の回帰テスト。
//!
//! 対象:
//! - KVStore のローカルファイル書き込みがイベントループを塞がないこと
//! - KVStore の API 失敗が WARNING に残り（空文字の例外でも原因が追える）、復旧も記録されること
//! - ServerAssistCog._dispatch が設定を読み直し、起動時ロード失敗後も welcome が復旧すること
//! - 自前API の許可テーブルに party_game_monthly_ranking が入っていること（今月のゲーム王）
//! - PartyRanking の月次ビュー失敗が WARNING に残り、リモート無効化が自動で解けること
//! - 即抜けRTA の同時参加で joins が落ちないこと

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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_db_health_regressions.py:12:0)

// import asyncio (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_db_health_regressions.py:18:0)

// import pathlib (mapped)

// import types (SimpleNamespace mapped)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        )
    })
}

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.guild_settings` has unresolved symbol(s): GuildSettings (tests/test_db_health_regressions.py:27:0)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_db_health_regressions.py:28:0)

pub use crate::tests::fake_kv_supabase::APIError;
// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_db_health_regressions.py:29:0)

// UNIMPLEMENTED: class KVStoreLoopBlockingTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:32:0)

// UNIMPLEMENTED: class KVStoreFailureLoggingTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:55:0)

// UNIMPLEMENTED: class GuildSettingsRecoveryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:89:0)

// UNIMPLEMENTED: class WelcomeDispatchRefreshTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:108:0)

// UNIMPLEMENTED: class ApiAllowlistTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_db_health_regressions.py:146:0)

// UNIMPLEMENTED: class _MonthlyClient: field `error` has no usable type annotation (from the __init__ parameter) (tests/test_db_health_regressions.py:165:0)

// UNIMPLEMENTED: class PartyRankingHealthTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:202:0)

// UNIMPLEMENTED: class SokunukeConcurrentJoinTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_db_health_regressions.py:232:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&__data_ROOT().to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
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
