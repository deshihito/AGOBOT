//! 人狼まわりのセーフティ修正（監査 A-1/A-3/A-4/B-5/E-11/E-12）の回帰テスト。
//!
//! 対象:
//! - A-1: game_restore ストアに jinrou が登録され、保存→再読込の往復が成立する
//! - A-3: 参加上限 24 人（25 人目を断る）
//! - A-4: 除外役職セレクト分割で全 26 役職が選べる／ADV_ROLES にネット民
//! - B-5: ActionSelectView の実行者検証
//! - E-11: 開始後の参加者 force_end は投了として Elo 記録経路を呼ぶ
//! - E-12: assign_roles がモジュール global random を使わない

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

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_safety_jinrou.py:14:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_safety_jinrou.py:16:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_safety_jinrou.py:23:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_safety_jinrou.py:24:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_safety_jinrou.py:26:0)

// project import `core.game.jinrou.entry` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.game` has unresolved symbol(s): JinrouGame (tests/test_safety_jinrou.py:30:0)

// UNIMPLEMENTED: project import `core.game.jinrou.ratings` has unresolved symbol(s): surrender_winner_is_wolf (tests/test_safety_jinrou.py:31:0)

// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): MAX_PLAYERS, ActionSelectView, AdvancedSetupView, RecruitView, SetupView (tests/test_safety_jinrou.py:32:0)

// UNIMPLEMENTED: function `_member` has unannotated parameter(s): uid, guild (tests/test_safety_jinrou.py:37:0)

// UNIMPLEMENTED: class SnapshotRoundtripTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_jinrou.py:44:0)

// UNIMPLEMENTED: class RecruitCapTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_safety_jinrou.py:94:0)

// UNIMPLEMENTED: class SetupRolesTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_safety_jinrou.py:129:0)

// UNIMPLEMENTED: class NightActionGuardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_safety_jinrou.py:167:0)

// UNIMPLEMENTED: class ForceEndSurrenderTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_safety_jinrou.py:238:0)

// UNIMPLEMENTED: class AssignRolesSystemRandomTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_safety_jinrou.py:311:0)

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
        for p in (ROOT, ROOT.join("tests")).into_iter() {
            if !Vec::<String>::new().contains(&format!("{}", p)) {
                {
                    let _ = 0;
                    let _ = format!("{}", p);
                };
            }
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
