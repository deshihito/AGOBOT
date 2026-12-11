//! boardNotify RTA 記録表示の連携広告枠（core/ads.py）のテスト。
//!
//! - クリエイティブのローテーション（一巡してラップ、空リストでは出ない）
//! - 広告枠は強制表示：ギルド別 ON/OFF の仕組みは撤去済みで、旧設定値
//!   （guild_settings の boardnotify.ads_enabled）が残っていても
//!   bump 記録 embed / 即抜け記録 embed の両方に常時枠が付くこと
//! - boardNotify 共通設定パネルに広告枠のトグルボタンが無いこと
//! Discord / DB には接続しない。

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

// UNIMPLEMENTED: import `itertools` has no Rust mapping (tests/test_boardnotify_ad_slot.py:12:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_boardnotify_ad_slot.py:15:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_boardnotify_ad_slot.py:16:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_boardnotify_ad_slot.py:19:0)

// project import `cogs.support` resolved via crate::

// project import `core` resolved via crate::

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel` has unresolved symbol(s): BumpRtaSettingsView (tests/test_boardnotify_ad_slot.py:31:0)

// UNIMPLEMENTED: project import `tests.test_bump_rta_record_ranks` has unresolved symbol(s): FakeDb, make_cog, make_message, seed_pending, sent_embed (tests/test_boardnotify_ad_slot.py:32:0)

// UNIMPLEMENTED: project import `tests.test_sokunuke_rta_improvements` has unresolved symbol(s): FakeStore, use_store (tests/test_boardnotify_ad_slot.py:35:0)

// UNIMPLEMENTED: project import `core.game.sokunuke_rta.cog` has unresolved symbol(s): SokuNukeRta (tests/test_boardnotify_ad_slot.py:36:0)

pub const LEGACY_SECTION: &str = "boardnotify";

pub const LEGACY_KEY: &str = "ads_enabled";

// UNIMPLEMENTED: class AdsFakeStore: field `_by_guild` has no usable type annotation (from the __init__ parameter) (tests/test_boardnotify_ad_slot.py:45:0)

// UNIMPLEMENTED: function `use_ads_store` has unannotated parameter(s): case, store (tests/test_boardnotify_ad_slot.py:67:0)

// UNIMPLEMENTED: function `ad_fields` has unannotated parameter(s): embed (tests/test_boardnotify_ad_slot.py:74:0)

// UNIMPLEMENTED: class CreativeRotationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_boardnotify_ad_slot.py:78:0)

// UNIMPLEMENTED: class ForcedDisplayApiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_boardnotify_ad_slot.py:124:0)

// UNIMPLEMENTED: class BumpRecordAdTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_boardnotify_ad_slot.py:131:0)

// UNIMPLEMENTED: class SokunukeRecordAdTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_boardnotify_ad_slot.py:157:0)

// UNIMPLEMENTED: class SettingsPanelTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_boardnotify_ad_slot.py:186:0)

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
        let mut T0 = datetime(2026, 11, 1, 0, 0, 0);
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
