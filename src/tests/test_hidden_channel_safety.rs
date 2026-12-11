//! 隠しチャンネル（Bot が閲覧できないチャンネル）対策のテスト。
//!
//! 2026-11-16 から、Bot が閲覧できないチャンネルは名前が ``___hidden___``
//! で届き、ID・種類・位置・親以外のフィールドは信頼できなくなる。
//! ここでは core/channel_safety.py の判定と、それを使う各機能が
//! 隠しチャンネルで壊れないことを確認する。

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

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_hidden_channel_safety.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_hidden_channel_safety.py:11:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_hidden_channel_safety.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_hidden_channel_safety.py:19:0)

pub use crate::core::channel_safety::HIDDEN_CHANNEL_LABEL;
pub use crate::core::channel_safety::HIDDEN_CHANNEL_NAME;
// UNIMPLEMENTED: project import `core.channel_safety` has unresolved symbol(s): channel_display_name, is_hidden_channel (tests/test_hidden_channel_safety.py:21:0)

// project import `core.support.server_setup` resolved via crate::

// UNIMPLEMENTED: project import `core.support.muted.cog` has unresolved symbol(s): Muted (tests/test_hidden_channel_safety.py:28:0)

// UNIMPLEMENTED: project import `core.support.server_assist` has unresolved symbol(s): usable_text_channels (tests/test_hidden_channel_safety.py:29:0)

// project import `core.support.server_assist.features` resolved via crate::

// UNIMPLEMENTED: project import `core.support.auth.cog` has unresolved symbol(s): sync_category_perms (tests/test_hidden_channel_safety.py:31:0)

// UNIMPLEMENTED: project import `tests.fake_kv_supabase` has unresolved symbol(s): FakeKVSupabase (tests/test_hidden_channel_safety.py:32:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_hidden_channel_safety.py:42:0)

// UNIMPLEMENTED: class HelperTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:62:0)

// UNIMPLEMENTED: class WelcomePickerTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:79:0)

// UNIMPLEMENTED: class UsableTextChannelsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_hidden_channel_safety.py:115:0)

// UNIMPLEMENTED: class ServerLogDisplayTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:125:0)

// UNIMPLEMENTED: class SyncCategoryPermsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:153:0)

// UNIMPLEMENTED: class MutedHideToggleTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_hidden_channel_safety.py:184:0)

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
        let mut ALL_PERMS =
            todo!("UNIMPLEMENTED: `types.SimpleNamespace()` has no Rust equivalent");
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
