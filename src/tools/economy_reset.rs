//! 経済リセット（インフレ対策A案のデプロイ後に1回だけ行う初期化、owner 用）。
//!
//! A案（ギャンブル配当のバンクロール原資化）のデプロイ確認後に、Bot を
//! 止めた状態で実行する。やること:
//!
//! - users テーブル（config.db_api）の全行を balance=RESET_BALANCE / debt=0 に
//! - data/economy_pool.json を pool=RESET_POOL / treasury=0 / 累計カウンタ全0 /
//!   last_release_date=実行日 に
//! - data/gambling.json の sessions と duels を空に（進行中ベットは残高
//!   リセット自体が精算に代わるため返金せず破棄する。users 側の内部状態は保持）
//!
//! コイン以外の資産（トークン保有・アイテム等）は触らない。
//!
//! 使い方（Bot の設置ディレクトリで、Bot と同じ環境変数・.env を読める状態で）:
//!
//!     python -m tools.economy_reset            # dry-run（既定、書き込みなし）
//!     python -m tools.economy_reset --apply    # バックアップを取って適用
//!     python -m tools.economy_reset --restore <backup-dir>  # バックアップから復元
//!
//! --apply は冪等: 既にリセット後の状態なら何も書かずにその旨を表示する。
//! バックアップは --backup-dir で指定でき、既定は
//! ~/BOT-backups/economy-reset-<日時>/ に users.json（全行）/
//! economy_pool.json / gambling.json / meta.json を保存する。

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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/economy_reset.py:28:0)

// import json (mapped)

// import sys (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Protocol) and is not erased (tools/economy_reset.py:33:0)

pub const RESET_BALANCE: i64 = 10000;

pub const RESET_POOL: i64 = 100000;

pub const PAGE_SIZE: i64 = 1000;

pub const _POOL_RESET_KEYS: (&str, &str, &str, &str, &str, &str, &str) = (
    "treasury",
    "total_recycled",
    "total_paid",
    "total_released",
    "total_boosted",
    "lottery_boost_pending",
    "total_house_paid",
);

// UNIMPLEMENTED: function reset_pool_state: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:57:0)

// UNIMPLEMENTED: function `clear_gambling_sessions` has unannotated parameter(s): raw (tools/economy_reset.py:66:0)

// UNIMPLEMENTED: function `summarize_users` has unannotated parameter(s): rows (tools/economy_reset.py:74:0)

// UNIMPLEMENTED: function `is_reset_state` has unannotated parameter(s): rows, pool_raw (tools/economy_reset.py:83:0)

// UNIMPLEMENTED: class UsersIO: inheritance from Protocol is not supported in v1 (tools/economy_reset.py:101:0)

// UNIMPLEMENTED: class DbApiUsersIO: field `_db` has no usable type annotation (from the __init__ parameter) (tools/economy_reset.py:113:0)

pub fn build_users_io() -> UsersIO {
    // project import `config` resolved via crate::
    DbApiUsersIO::new(config.db_api)
}

// UNIMPLEMENTED: function _read_json: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:153:0)

// UNIMPLEMENTED: function `_write_json` has unannotated parameter(s): payload (tools/economy_reset.py:160:0)

// UNIMPLEMENTED: function describe_current: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:171:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tools/economy_reset.py:184:0)

// UNIMPLEMENTED: function restore_backup: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:227:0)

// UNIMPLEMENTED: function `_print_summary` has unannotated parameter(s): summary (tools/economy_reset.py:250:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tools/economy_reset.py:260:0)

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
        __xlate_raise("SystemExit", format!("{}", todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")));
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
