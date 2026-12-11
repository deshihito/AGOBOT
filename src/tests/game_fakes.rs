//! ゲーム系 cog（ダウト・UNO・人狼）の流れをテストするための偽の Discord 部品。Discord には接続しない。
//!
//! - ``fast_time()``: ``asyncio.sleep`` を 1/1000 の速さにする（60 秒の募集待ちが 0.06 秒で終わる）。
//!   テスト側で実時間だけ待ちたいときは ``real_sleep`` を使う。
//! - ``FakeGuild`` / ``FakeMember`` / ``FakeChannel`` / ``FakeInteraction``: cog が使う属性だけを持つ軽い偽物。
//!   送ったメッセージは ``FakeChannel.sent`` に、インタラクションへの返信は ``FakeInteraction.response.sent`` に残る。
//! - ``press(view, name, interaction)``: View のボタン（デコレータで付けたメソッド名）を押す。
//! - ``choose(select, value, interaction)``: セレクトメニューで値を選ぶ。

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

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (tests/game_fakes.py:12:0)

// UNIMPLEMENTED: import `itertools` has no Rust mapping (tests/game_fakes.py:13:0)

// import os (mapped)

// import sys (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/game_fakes.py:17:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/game_fakes.py:26:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: decorator `@contextlib.contextmanager` is unsupported by default (tests/game_fakes.py:38:0)
// UNIMPLEMENTED: function `fast_time` has unannotated parameter(s): scale (tests/game_fakes.py:38:0)

// UNIMPLEMENTED: class FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:45:0)

// UNIMPLEMENTED: function `_view_texts` has unannotated parameter(s): view (tests/game_fakes.py:80:0)

pub struct FakeRole {}
impl FakeRole {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): role_id, name (tests/game_fakes.py:95:4)
}

// UNIMPLEMENTED: class FakeGuild: field `roles` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:99:0)

// UNIMPLEMENTED: class FakeMember: field `id` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:123:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:153:0)

// UNIMPLEMENTED: class FakeResponse: field `interaction` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:174:0)

// UNIMPLEMENTED: class FakeFollowup: field `channel` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:207:0)

// UNIMPLEMENTED: class FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:218:0)

// UNIMPLEMENTED: class FakeBot: field `channels` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:234:0)

// UNIMPLEMENTED: class FakeChatMessage: field `author` has no usable type annotation (from the __init__ parameter) (tests/game_fakes.py:249:0)

// UNIMPLEMENTED: function `find_item` has unannotated parameter(s): view, name (tests/game_fakes.py:263:0)

// UNIMPLEMENTED: function `press` has unannotated parameter(s): view, name, interaction (tests/game_fakes.py:276:0)

// UNIMPLEMENTED: function `choose` has unannotated parameter(s): select, value, interaction (tests/game_fakes.py:280:0)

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
        party_ranking._shared = party_ranking.PartyRanking();
        let mut real_sleep = asyncio.sleep;
        let mut _ids = itertools.count(10000);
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
