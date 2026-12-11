//! 監査 #10「常時フッター／定型文の棚卸し」の結果を固定するテスト。
//!
//! - /help: 📖 の凡例はカテゴリページ全ページのフッターから、概要（入口）へ移設
//! - /game: 詳細・ランキングの静的フッターを削除
//! - UNO 募集: ボタン説明の静的フッターを削除
//! Discord には接続しない。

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

// import sys (mapped)

// import types (types) (erased)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_static_footers.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_static_footers.py:21:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_static_footers.py:22:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_static_footers.py:24:0)

pub use crate::tests::test_all_commands::USER_ID;
// UNIMPLEMENTED: project import `tests.test_all_commands` has unresolved symbol(s): fake_interaction (tests/test_static_footers.py:25:0)

// project import `core.game.hub.cog` resolved via crate::

// project import `core.game.uno.cog` resolved via crate::

// UNIMPLEMENTED: project import `cogs.help` has unresolved symbol(s): category_pages, overview_embed (tests/test_static_footers.py:29:0)

pub use crate::core::game::hub::game_guides::GAME_ORDER;

pub const BOOK_LEGEND: &str = "はガイド（くわしい説明）があるコマンドです";

pub fn _catalog() -> Value {
    serde_json::json!({ "categories": vec![HashMap::from([("id".to_string(), "general"), ("label".to_string(), "一般"), ("description".to_string(), "日常機能"), ("guide".to_string(), "")])], "commands": vec![serde_json::json!({ "name": "general", "kind": "slash", "hidden": false, "category": "general", "usage": "/general", "summary": "一般機能の操作パネルを表示します", "guide": "ガイド本文", "permissions": vec![], "options": vec![], "aliases": vec![], "guild_only": false })] })
}

// UNIMPLEMENTED: class HelpFooterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_static_footers.py:49:0)

// UNIMPLEMENTED: class GameFooterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_static_footers.py:63:0)

// UNIMPLEMENTED: class UnoLobbyFooterTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_static_footers.py:77:0)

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
        if !Vec::<String>::new().contains(&ROOT.join("tests").to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.join("tests").to_string_lossy().into_owned();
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
