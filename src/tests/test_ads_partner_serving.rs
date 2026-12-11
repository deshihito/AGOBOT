//! 連携広告枠のパートナー広告配信（core/ads.py フェーズ2）のテスト。
//!
//! - 配信対象の選別（承認済み・guild_registry に現存するものだけ。
//!   掲載期限は無いので expires_at は無視する）
//! - 配分（承認広告がある間はハウス25%＋承認広告均等、0件なら従来どおり）
//! - キャッシュ（60秒TTL、読み込み失敗時は手元のキャッシュで継続）
//! - 裏読み込みの予約（pick_creative からのスケジュール）
//! Discord / DB には接続しない（KV はフェイクに差し替える）。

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

// import asyncio (mapped)

// UNIMPLEMENTED: import `itertools` has no Rust mapping (tests/test_ads_partner_serving.py:13:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_ads_partner_serving.py:16:0)

// import datetime (mapped)

// import pathlib (mapped)

// project import `core` resolved via crate::

pub const REGISTRY: &[(&str, &[(&str, &str)])] =
    &[("111", &[("name", "対象鯖")]), ("222", &[("name", "別鯖")])];

// UNIMPLEMENTED: return type of `record` cannot be determined uniquely from its return statements (tests/test_ads_partner_serving.py:35:0)

// UNIMPLEMENTED: class FakeKv: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_ads_partner_serving.py:48:0)

pub struct AdsStateMixin {}
impl AdsStateMixin {
    pub fn setUp(&self) {
        self._old = (
            ads._slot_counter,
            ads._house_counter,
            ads._partner_counter,
            ads._partner_creatives,
            ads._partner_loaded_at,
            ads._kv_factory,
        );
        ads._slot_counter = itertools.count();
        ads._house_counter = itertools.count();
        ads._partner_counter = itertools.count();
        ads._partner_creatives = vec![];
        ads._partner_loaded_at = ads.time.monotonic();
        self.addCleanup(self._restore);
    }
    pub fn _restore(&self) {
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_ads_partner_serving.py:77:8)
    }
}

// UNIMPLEMENTED: class RecordFilterTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_ads_partner_serving.py:81:0)

// UNIMPLEMENTED: class DistributionTest: inheritance from AdsStateMixin, unittest.TestCase is not supported in v1 (tests/test_ads_partner_serving.py:132:0)

// UNIMPLEMENTED: class RefreshTest: inheritance from AdsStateMixin, unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_ads_partner_serving.py:160:0)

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
        let mut NOW = datetime(2026, 11, 10, 0, 0, 0);
        let mut FUTURE = todo!("UNIMPLEMENTED: binary operator `+` on datetime types (None, Some("__XlateTimedelta")) is unsupported").isoformat();
        let mut PAST = todo!("UNIMPLEMENTED: binary operator `-` on datetime types (None, Some("__XlateTimedelta")) is unsupported").isoformat();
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
