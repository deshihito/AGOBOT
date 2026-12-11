//! グローバルVCの追加機能（参加者数・グロチャ自動接続・メンバー確認）のテスト。
//!
//! Discord には接続しない。対象:
//! - rooms.py: text_chat の永続化、_room_members / _room_user_count
//! - chat.py: _auto_link_text_chat（VC参加に連動するグロチャ自動接続）
//! - ui.py: _TextChatToggleView（作成直後の ON/OFF 切り替え）
//! - manage.py: _members_impl（参加者全員の画像表示）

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

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_gvc_room_extras.py:15:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_gvc_room_extras.py:17:0)

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

pub use crate::core::vc::globalvc::chat::ChatMixin;

pub use crate::core::vc::globalvc::rooms::RoomConfig;

// UNIMPLEMENTED: project import `core.vc.globalvc.ui` has unresolved symbol(s): _TextChatToggleView (tests/test_gvc_room_extras.py:31:0)

// UNIMPLEMENTED: function `_walk_items` has unannotated parameter(s): item (tests/test_gvc_room_extras.py:34:0)

// UNIMPLEMENTED: function `_view_text` has unannotated parameter(s): view (tests/test_gvc_room_extras.py:40:0)

// UNIMPLEMENTED: function `_media_urls` has unannotated parameter(s): view (tests/test_gvc_room_extras.py:51:0)

// UNIMPLEMENTED: function `fake_member` has unannotated parameter(s): user_id, name, bot (tests/test_gvc_room_extras.py:63:0)

// UNIMPLEMENTED: function `fake_client` has unannotated parameter(s): guild_id, guild_name, members (tests/test_gvc_room_extras.py:67:0)

// UNIMPLEMENTED: class RoomStateTestCase: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_extras.py:73:0)

// UNIMPLEMENTED: class TextChatPersistenceTest: inheritance from RoomStateTestCase is not supported in v1 (tests/test_gvc_room_extras.py:98:0)

// UNIMPLEMENTED: class RoomMembersTest: inheritance from RoomStateTestCase is not supported in v1 (tests/test_gvc_room_extras.py:112:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_room_extras.py:124:0)

// UNIMPLEMENTED: class AutoLinkTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_extras.py:141:0)

// UNIMPLEMENTED: class FakeResponder: field `channel` has no usable type annotation (from the __init__ parameter) (tests/test_gvc_room_extras.py:169:0)

// UNIMPLEMENTED: class MembersImplTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_extras.py:183:0)

// UNIMPLEMENTED: class ToggleViewTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_extras.py:214:0)

// UNIMPLEMENTED: class BoardSafeNameTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_extras.py:243:0)

// UNIMPLEMENTED: class MembersRowContentTest: inheritance from RoomStateTestCase, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_gvc_room_extras.py:263:0)

// UNIMPLEMENTED: class MembersWiringTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_gvc_room_extras.py:301:0)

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
