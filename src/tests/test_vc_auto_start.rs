//! VC参加時の自動開始（core/vc/auto_start.py）のテスト。Discord には接続しない。
//!
//! - 設定の保存/読込と既定 OFF
//! - 発動判定（新規参加のみ・復旧時なし・既存有効時は冪等・人がいないと開始しない）
//! - 失敗分離（1機能の失敗が他機能と参加を巻き込まない）
//! - VoiceSessionManager の新規セッションでのみフックが呼ばれること

use std::collections::HashMap;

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

// import asyncio (mapped)

// import os (mapped)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_vc_auto_start.py:12:0)

// import pathlib (mapped)

// project import `core.support` resolved via crate::

// project import `core.vc` resolved via crate::

pub use crate::core::vc::auto_start::VC_AUTO_START_SECTION;
// UNIMPLEMENTED: project import `core.vc.auto_start` has unresolved symbol(s): get_vc_auto_start_settings, plan_auto_start (tests/test_vc_auto_start.py:24:0)

pub struct FakeKV {
    pub data: Value,
}
impl FakeKV {
    pub fn new() -> Self {
        Self {
            data: serde_json::json!({}),
        }
    }
    pub fn load_local(&self) -> Value {
        serde_json::json!({})
    }
    pub async fn load_all(&self) -> Value {
        self.data
    }
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value, wait (tests/test_vc_auto_start.py:41:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key, wait (tests/test_vc_auto_start.py:44:4)
}

// UNIMPLEMENTED: return type of `make_store` cannot be determined uniquely from its return statements (tests/test_vc_auto_start.py:48:0)

// UNIMPLEMENTED: class SettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:52:0)

// UNIMPLEMENTED: class PlanTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_vc_auto_start.py:78:0)

// UNIMPLEMENTED: class FakeMember: field `voice` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:111:0)

// UNIMPLEMENTED: class FakeVoiceChannel: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:119:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_vc_auto_start.py:127:0)

// UNIMPLEMENTED: class FakeTextChannel: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:143:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:164:0)

// UNIMPLEMENTED: class FakeSession: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:175:0)

pub struct FakeTTSCog {
    pub read_channels: Value,
    pub calls: i64,
    pub fail: bool,
}
impl FakeTTSCog {
    pub fn new(fail: bool) -> Self {
        Self {
            read_channels: serde_json::json!({}),
            calls: 0,
            fail,
        }
    }
    // UNIMPLEMENTED: function `_start_impl` has unannotated parameter(s): r, channel (tests/test_vc_auto_start.py:190:4)
}

pub struct FakeTranscriptionCog {
    pub sessions: Value,
    pub calls: i64,
}
impl FakeTranscriptionCog {
    pub fn new() -> Self {
        Self {
            sessions: serde_json::json!({}),
            calls: 0,
        }
    }
    // UNIMPLEMENTED: function `_transcribe_impl` has unannotated parameter(s): r, action, channel (tests/test_vc_auto_start.py:202:4)
}

pub struct FakeMusicCog {
    pub state: Value,
    pub calls: i64,
}
impl FakeMusicCog {
    pub fn new() -> Self {
        Self {
            state: serde_json::json!({}),
            calls: 0,
        }
    }
    // UNIMPLEMENTED: function `get_state` has unannotated parameter(s): guild_id (tests/test_vc_auto_start.py:212:4)
    // UNIMPLEMENTED: function `_panel_impl` has unannotated parameter(s): r (tests/test_vc_auto_start.py:215:4)
}

// UNIMPLEMENTED: class FakeGlobalCog: field `manager` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:220:0)

// UNIMPLEMENTED: class FakeManager: field `_session` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:232:0)

// UNIMPLEMENTED: class FakeBot: field `_cogs` has no usable type annotation (from the __init__ parameter) (tests/test_vc_auto_start.py:240:0)

// UNIMPLEMENTED: class RunnerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:249:0)

// UNIMPLEMENTED: class AcquireHookTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_vc_auto_start.py:351:0)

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
