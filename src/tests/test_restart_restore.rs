//! 再起動復旧（切れても死なない）のテスト。Discord には接続しない。
//!
//! - core/vc/voice_restore.py: スナップショットの serialize/deserialize 往復、壊れた JSON の吸収
//! - core/vc/voice_session.py: acquire/release に連動したセッションスナップショットの保存・削除
//! - core/vc/music/entry.py: 再生状態のシリアライズ、復旧可否判定（人がいる/いない・チャンネル欠落）、
//!   再生再開と一時停止のままの復旧、音楽パネルの取り直し
//! - core/vc/globalvc/entry.py: ROOMS（ルーム定義）の永続化往復、参加状態の復旧可否判定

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

// import asyncio (mapped)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import time (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_restart_restore.py:17:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_restart_restore.py:19:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_restart_restore.py:28:0)

// project import `core.vc` resolved via crate::

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.music` resolved via crate::

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:37:0)

// UNIMPLEMENTED: class FakeTextChannel: field `fetched_message` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:45:0)

pub struct FakeVC {
    pub connected: bool,
}
impl FakeVC {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): channel (tests/test_restart_restore.py:60:4)
    pub fn is_connected(&self) -> bool {
        self.connected
    }
    // UNIMPLEMENTED: function `disconnect` has unannotated parameter(s): force (tests/test_restart_restore.py:67:4)
    // UNIMPLEMENTED: function `move_to` has unannotated parameter(s): channel (tests/test_restart_restore.py:72:4)
}

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:76:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_restart_restore.py:89:0)

// UNIMPLEMENTED: function `make_bot` has unannotated parameter(s): guilds, channels (tests/test_restart_restore.py:103:0)

// UNIMPLEMENTED: class StoreTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_restart_restore.py:113:0)

// UNIMPLEMENTED: class VoiceRestoreStoreTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:125:0)

// UNIMPLEMENTED: class SessionPersistenceTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:173:0)

// UNIMPLEMENTED: class MusicSnapshotTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:219:0)

// UNIMPLEMENTED: class MusicRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:257:0)

// UNIMPLEMENTED: class GvcRoomsTest: inheritance from StoreTestCase is not supported in v1 (tests/test_restart_restore.py:347:0)

// UNIMPLEMENTED: class GvcRestoreTest: inheritance from StoreTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_restart_restore.py:384:0)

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
