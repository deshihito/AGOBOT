//! 再起動復旧の配線完全性テスト。
//!
//! A-1（人狼が game_restore.GAME_IDS 未登録で復旧が丸ごと死んだ）/
//! A-2（五目並べ・四目並べは GAME_IDS 登録済みで保存・復旧も実装済みなのに、
//! main.py の復旧ディスパッチに無く起動時に呼ばれなかった）型の事故を防ぐため、
//! 次を機械的に検証する:
//!
//! - GAME_IDS の各 game_id について、対応するゲーム cog（cogs/game.py の
//!   登録テーブル経由で特定する、モジュール内で定義された restore_after_restart
//!   持ち Cog クラス）が main.py の _restore_voice_sessions の
//!   ディスパッチ一覧に含まれていること
//! - 逆向き: GAME_IDS 外のゲーム cog がディスパッチ一覧に含まれていないこと
//!   （保存側が GAME_IDS で弾かれ、復旧だけが空回りする事故を防ぐ）
//! - main.py の復旧件数ログ用対応表 GAME_RESTORE_COG_IDS が
//!   GAME_IDS と過不足なく一致すること
//!
//! main.py は import すると Bot 本体が生成されるため、ast で静的に読む。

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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_restore_wiring.py:20:0)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_restore_wiring.py:21:0)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_restore_wiring.py:22:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_restore_wiring.py:25:0)

// import pathlib (mapped)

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

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_restore_wiring.py:41:0)

// project import `cogs.game` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: return type of `_main_tree` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:47:0)

// UNIMPLEMENTED: return type of `dispatch_cog_names` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:51:0)

// UNIMPLEMENTED: return type of `logged_game_cog_ids` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:64:0)

// UNIMPLEMENTED: return type of `restore_capable_game_cogs` cannot be determined uniquely from its return statements (tests/test_restore_wiring.py:77:0)

// UNIMPLEMENTED: class RestoreWiringTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_restore_wiring.py:92:0)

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
            ("GROQ_API_KEY".to_string(), "dummy-key"),
            ("GEMINI_API_KEY".to_string(), "dummy-key"),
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
