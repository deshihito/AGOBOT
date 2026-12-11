//! VC の持ち主管理（core/vc/voice_session.py）と、各ボイス機能の乗り換えのテスト。Discord には接続しない。
//!
//! 偽の VoiceClient / ボイスチャンネル / サーバーを使って、
//! - 別の機能が使用中なら追い出さずに断ること（バグ10）
//! - 開始した本人・管理者は force で切り替えられること
//! - 誰もいない状態が続くと退出すること、外部から切断されたら後片付けすること
//! - グローバルVC の参加・退出（/voice community）が「参加中のまま」残らないこと
//! - 録音が上限時間で自動停止すること
//! を確かめる。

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

// import os (mapped)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_voice_session.py:16:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_voice_session.py:18:0)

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_voice_session.py:27:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_voice_session.py:30:0)

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.rec` resolved via crate::

// project import `core.vc` resolved via crate::

pub const BOT_ID: i64 = 1;

// UNIMPLEMENTED: class FakeMember: field `guild_permissions` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:39:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_voice_session.py:47:0)

// UNIMPLEMENTED: class FakeTextChannel: field `plain_contents` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:63:0)

pub struct FakeVC {
    pub disconnect_calls: i64,
    pub mode: String,
}
impl FakeVC {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): channel (tests/test_voice_session.py:91:4)
    // UNIMPLEMENTED: return type of `is_connected` cannot be determined uniquely from its return statements (tests/test_voice_session.py:97:4)
    // UNIMPLEMENTED: function `disconnect` has unannotated parameter(s): force (tests/test_voice_session.py:100:4)
    // UNIMPLEMENTED: function `move_to` has unannotated parameter(s): channel (tests/test_voice_session.py:108:4)
    // UNIMPLEMENTED: function `listen` has unannotated parameter(s): sink (tests/test_voice_session.py:111:4)
    // UNIMPLEMENTED: return type of `is_listening` cannot be determined uniquely from its return statements (tests/test_voice_session.py:115:4)
    pub fn stop_listening(&self) {
        self.listening = false;
    }
    // UNIMPLEMENTED: function `play` has unannotated parameter(s): source, after (tests/test_voice_session.py:121:4)
    pub fn stop(&self) {
        self.playing = false;
    }
    // UNIMPLEMENTED: return type of `is_playing` cannot be determined uniquely from its return statements (tests/test_voice_session.py:127:4)
    pub fn is_paused(&self) -> bool {
        false
    }
}

// UNIMPLEMENTED: class FakeVoiceChannel: field `members` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:134:0)

// UNIMPLEMENTED: class FakeGuild: field `voice_client` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:147:0)

// UNIMPLEMENTED: function `make_world` has unannotated parameter(s): guild_id (tests/test_voice_session.py:158:0)

// UNIMPLEMENTED: return type of `make_bot` cannot be determined uniquely from its return statements (tests/test_voice_session.py:172:0)

// UNIMPLEMENTED: function `fake_ctx` has unannotated parameter(s): world, author, bot (tests/test_voice_session.py:182:0)

// UNIMPLEMENTED: function `state` has unannotated parameter(s): channel (tests/test_voice_session.py:189:0)

// UNIMPLEMENTED: class Recorder: field `reasons` has no usable type annotation (from the __init__ parameter) (tests/test_voice_session.py:193:0)

// UNIMPLEMENTED: function `settle` has unannotated parameter(s): times (tests/test_voice_session.py:201:0)

// UNIMPLEMENTED: class ManagerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:207:0)

// UNIMPLEMENTED: class CogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:425:0)

// UNIMPLEMENTED: class MusicTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_voice_session.py:578:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&__data_ROOT().to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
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
