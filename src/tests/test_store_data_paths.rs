//! 保存先パスずれ (core 再編成 #505–#514) の移行テスト。
//!
//! 再編成で各ストアモジュールが1階層深くなった際、保存先が本来の
//! ``<repo>/data/`` から ``<repo>/core/data/`` (zetamodoki_custom は
//! ``core/game/data/``) にずれていた。
//!
//! 移行読み取りの意味論 (2026-11-16 変更、PR #525 の MIQ と同じ方式):
//!
//! - 既定の保存先が ``<repo>/data/<file>`` を指すこと (パス回帰)
//! - 旧パスにだけデータがある場合は初回移行として読み込めること
//! - 両パスにある場合は正規パスが正で、旧パスは無視されること
//!   (旧意味論の stray 優先・マージは、経済リセット等の正規パス側の
//!   変更を凍結 stray が毎起動巻き戻すため廃止した)
//! - 両パスにある場合、警告ログは同じ stray につき1回だけ出ること
//! - 環境変数で保存先が指定されている場合は移行しないこと
//!
//! を13ストア分確認する。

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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_store_data_paths.py:26:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_store_data_paths.py:28:0)

// project import `core.support` resolved via crate::

// project import `core.game` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// project import `core.game.zeta` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.general.market` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

// project import `core.vc` resolved via crate::

pub fn __data_REPO_ROOT() -> &'static PathBuf {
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

// UNIMPLEMENTED: function _clean_env: return type annotation has no Rust equivalent in v1 (tests/test_store_data_paths.py:63:0)

// UNIMPLEMENTED: class DefaultPathRegressionTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:67:0)

// UNIMPLEMENTED: class _MigrationBase: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:91:0)

// UNIMPLEMENTED: class DataPathsHelperTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:117:0)

// UNIMPLEMENTED: class ItemsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:192:0)

// UNIMPLEMENTED: class MarketMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:236:0)

// UNIMPLEMENTED: class EconomyPoolMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:255:0)

// UNIMPLEMENTED: class GamblingMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:273:0)

// UNIMPLEMENTED: class EloMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:293:0)

// UNIMPLEMENTED: class GameRecordsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:309:0)

// UNIMPLEMENTED: class GameRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:325:0)

// UNIMPLEMENTED: class LotteryMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:340:0)

// UNIMPLEMENTED: class MiningMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:381:0)

// UNIMPLEMENTED: class PrisonMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:395:0)

// UNIMPLEMENTED: class UsageStatsMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:412:0)

// UNIMPLEMENTED: class VoiceRestoreMigrationTest: inheritance from _MigrationBase is not supported in v1 (tests/test_store_data_paths.py:453:0)

// UNIMPLEMENTED: class ZetaMigrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_store_data_paths.py:469:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let _ = 0;
            let _ = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned();
        };
        let mut STORES = vec![
            (items, "items.json", "ITEMS_DATA_PATH"),
            (market, "market.json", "MARKET_DATA_PATH"),
            (economy_pool, "economy_pool.json", "ECONOMY_POOL_DATA_PATH"),
            (gambling, "gambling.json", "GAMBLING_DATA_PATH"),
            (elo, "elo_ratings.json", "ELO_RATINGS_PATH"),
            (game_records, "game_records.json", "GAME_RECORDS_PATH"),
            (game_restore, "game_restore.json", "GAME_RESTORE_DATA_PATH"),
            (lottery, "lottery.json", "LOTTERY_DATA_PATH"),
            (mining, "mining.json", "MINING_DATA_PATH"),
            (prison, "prison.json", "PRISON_DATA_PATH"),
            (usage_stats, "usage_stats.json", "USAGE_STATS_PATH"),
            (
                voice_restore,
                "voice_restore.json",
                "VOICE_RESTORE_DATA_PATH",
            ),
        ];
        let mut ALL_ENV_NAMES = STORES
            .into_iter()
            .filter_map(|__comp_item| {
                let (_, _, env) = __comp_item.clone();
                Some(env)
            })
            .collect::<Vec<_>>()
            + vec!["ZETAMODOKI_CUSTOM_PATH".to_string()];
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
