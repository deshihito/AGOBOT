//! 個人オプトアウト設定（される側の拒否）。
//!
//! 「自分の発言を対象にしないでほしい」というユーザー単位の設定。
//! サーバー単位の BOT fixer（管理者の制限）とは別物で、こちらは本人が
//! 自分の発言についてだけ決める。
//!
//! - commentgacha: コメントガチャで自分の発言が掘り返されない
//! - imakita: 今北産業の要約材料に自分の発言が入らない
//!
//! MIQ の引用拒否は既存の MIQ 設定（miq prefs の refuse）が正で、
//! ここには含めない（パネル側は同じ prefs を読み書きする）。
//!
//! 保存は他の個人設定（翻訳・AIモデル）と同じ KVStore 方式:
//! 読み取りは load_local からの同期参照、書き込みは set。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

pub use crate::core::support::storage::KVStore;

pub const OPTOUT_NAMESPACE: &str = "optout_preferences";

pub const FEATURE_COMMENTGACHA: &str = "commentgacha";

pub const FEATURE_IMAKITA: &str = "imakita";

pub fn __data_FEATURES() -> &'static (String, String) {
    static DATA: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            FEATURE_COMMENTGACHA.to_string(),
            FEATURE_IMAKITA.to_string(),
        )
    })
}

pub fn __data_FEATURE_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (FEATURE_COMMENTGACHA).to_string(),
                    serde_json::to_value(&("コメントガチャで掘り返さない")).unwrap(),
                ),
                (
                    (FEATURE_IMAKITA).to_string(),
                    serde_json::to_value(&("今北産業の要約に使わない")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __global__store() -> &'static std::sync::Mutex<KVStore> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<KVStore>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")))
}

pub async fn ensure_loaded() {
    (__global__store().lock().unwrap().clone().load_all()).await;
}

// UNIMPLEMENTED: function `_raw` has unannotated parameter(s): store (core/general/optout.py:41:0)

pub fn get_optouts(user_id: i64, store: Option<FakeStore>) -> HashMap<String, bool> {
    let mut raw = _raw(user_id, store);
    {
        let __t = (__data_FEATURES());
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    }
    .map(|feature| (feature, __get(&raw, &feature) == true))
    .collect::<std::collections::HashMap<_, _>>()
}

pub fn is_opted_out(user_id: Option<i64>, feature: String, store: Option<FakeStore>) -> bool {
    if user_id.is_none() || !__data_FEATURES().contains(&feature) {
        return false;
    }
    get_optouts(user_id.unwrap(), store)
        .get(&feature)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", feature)))
        .clone()
}

pub async fn set_optout(
    user_id: i64,
    feature: String,
    value: bool,
    mut store: Option<FakeStore>,
) -> HashMap<String, bool> {
    if !__data_FEATURES().contains(&feature) {
        __xlate_raise(
            "ValueError",
            format!("{}", format!("未知のオプトアウト対象です: {}", feature)),
        );
    }
    store = {
        let __v = (store).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            __global__store().lock().unwrap().clone()
        }
    };
    let mut current = _raw(user_id, store);
    let mut values = {
        let __t = (__data_FEATURES());
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    }
    .map(|name| (name, __get(&current, &name) == true))
    .collect::<std::collections::HashMap<_, _>>();
    values.insert(feature, value);
    if values
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .cloned()
        .any(|__x| __x)
    {
        (store.set(format!("{}", user_id), values)).await;
    } else if hasattr(store, "delete") {
        (store.delete(format!("{}", user_id))).await;
    } else {
        (store.set(format!("{}", user_id), values)).await;
    }
    values
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/optout.py:80:0)

fn main() {}
