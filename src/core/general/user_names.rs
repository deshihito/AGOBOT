//! ランキング等でのユーザー名解決（メンションを使わない通常表記用）。
//!
//! ランキングはグローバル（全サーバー横断）集計のため、載るユーザーの多くは
//! 実行したサーバーのメンバーではない。Discord ではサーバーにいないユーザーの
//! メンション（<@id>）が「不明のユーザー」と表示されてしまうので、ランキング類の
//! 氏名はメンションではなく通常のユーザー名テキストで出す（2026-11-06 の方針）。
//!
//! 解決順: 保存名 → モジュール内キャッシュ（TTL 1時間）→ bot.get_user（キャッシュ）
//! → bot.fetch_user（ギルド所属を問わないので unknown にならない）。
//! fetch は表示件数分（最大25件）に絞り、結果はキャッシュして API 連打を防ぐ。
//! 全て失敗した場合のフォールバックは ``ユーザー(…{ID下4桁})`` で全箇所統一する。

use std::collections::HashMap;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}

// from __future__ import annotations (compile-time only)

// import time (mapped)

pub fn __global__CACHE() -> &'static std::sync::Mutex<HashMap<i64, (String, f64)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<i64, (String, f64)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub const _CACHE_TTL: f64 = 3600.0;

pub const _MAX_FETCH: i64 = 25;

pub const _CACHE_SWEEP_SIZE: i64 = 8192;

// UNIMPLEMENTED: function `fallback_name` has unannotated parameter(s): user_id (core/general/user_names.py:27:0)

pub fn _cache_get(user_id: i64) -> Option<String> {
    let mut entry = __global__CACHE()
        .lock()
        .unwrap()
        .clone()
        .get(&user_id)
        .cloned();
    if entry.is_none() {
        return { None };
    }
    let (mut name, mut saved_at) = entry.clone().unwrap();
    if __xlate_monotonic() - saved_at > _CACHE_TTL {
        {
            let __ga0 = user_id;
            let __ga1 = ();
            let mut __g = __global__CACHE().lock().unwrap();
            __g.remove(&__ga0).unwrap_or(__ga1)
        };
        return { None };
    }
    Some(name)
}

pub fn _cache_put(user_id: i64, name: String) {
    if !(name).is_empty() {
        if ((__global__CACHE().lock().unwrap().clone()).len() as i64) >= _CACHE_SWEEP_SIZE {
            let mut now = __xlate_monotonic();
            for key in __global__CACHE()
                .lock()
                .unwrap()
                .clone()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<_>>()
                .iter()
                .filter_map(|__comp_item| {
                    let (k, (_, saved_at)) = __comp_item.clone();
                    if now - saved_at > _CACHE_TTL {
                        Some(k)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
            {
                {
                    let __ga0 = key;
                    let __ga1 = ();
                    let mut __g = __global__CACHE().lock().unwrap();
                    __g.remove(&__ga0).unwrap_or(__ga1)
                };
            }
        }
        {
            let __k = user_id;
            let __v = (name, __xlate_monotonic());
            __global__CACHE().lock().unwrap().insert(__k, __v);
        }
    }
}

// UNIMPLEMENTED: function `cached_display_name` has unannotated parameter(s): bot, user_id (core/general/user_names.py:53:0)

// UNIMPLEMENTED: function `resolve_display_names` has unannotated parameter(s): bot, user_ids (core/general/user_names.py:77:0)

pub async fn display_name(bot: FakeBot, user_id: i64, stored: Option<String>) -> String {
    let mut names = (resolve_display_names(
        bot,
        vec![user_id],
        if (stored).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(HashMap::from([(user_id, stored.clone().unwrap())]))
        } else {
            {
                let _ = (());
                None
            }
        },
    ))
    .await;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<String> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                return Some(__str_of(
                    &(__get_or(
                        &names,
                        (user_id as i64),
                        serde_json::to_value(&(fallback_name(user_id))).unwrap(),
                    )),
                ));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                return Some(fallback_name(user_id));
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    unreachable!();
}

fn main() {}
