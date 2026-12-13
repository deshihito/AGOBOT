//! レベルアップカードのテーマと、ユーザーごとのカード設定。
//!
//! テーマは render_levelup_card (cogs/general.py) の配色パレット。
//! ユーザー設定は ai_preferences と同じ KVStore 方式で永続化する。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
    }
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// from __future__ import annotations (compile-time only)

// typing import (Any) (erased)

pub use crate::core::support::storage::KVStore;

pub fn __global__store() -> &'static std::sync::Mutex<KVStore> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<KVStore>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")))
}

pub fn __data_THEMES() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("default").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("デフォルト")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(255)).unwrap(),
                                        serde_json::to_value(&(255)).unwrap(),
                                        serde_json::to_value(&(255)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(44)).unwrap(),
                                        serde_json::to_value(&(52)).unwrap(),
                                        serde_json::to_value(&(74)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(150)).unwrap(),
                                        serde_json::to_value(&(156)).unwrap(),
                                        serde_json::to_value(&(170)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(228)).unwrap(),
                                        serde_json::to_value(&(232)).unwrap(),
                                        serde_json::to_value(&(240)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(59)).unwrap(),
                                        serde_json::to_value(&(91)).unwrap(),
                                        serde_json::to_value(&(255)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(127)).unwrap(),
                                        serde_json::to_value(&(178)).unwrap(),
                                        serde_json::to_value(&(201)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("ocean").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("オーシャン")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(233)).unwrap(),
                                        serde_json::to_value(&(240)).unwrap(),
                                        serde_json::to_value(&(255)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(48)).unwrap(),
                                        serde_json::to_value(&(84)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(120)).unwrap(),
                                        serde_json::to_value(&(134)).unwrap(),
                                        serde_json::to_value(&(168)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(203)).unwrap(),
                                        serde_json::to_value(&(219)).unwrap(),
                                        serde_json::to_value(&(250)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(37)).unwrap(),
                                        serde_json::to_value(&(99)).unwrap(),
                                        serde_json::to_value(&(235)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(96)).unwrap(),
                                        serde_json::to_value(&(165)).unwrap(),
                                        serde_json::to_value(&(250)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sakura").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("サクラ")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(255)).unwrap(),
                                        serde_json::to_value(&(241)).unwrap(),
                                        serde_json::to_value(&(246)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(84)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(62)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(178)).unwrap(),
                                        serde_json::to_value(&(130)).unwrap(),
                                        serde_json::to_value(&(152)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(251)).unwrap(),
                                        serde_json::to_value(&(207)).unwrap(),
                                        serde_json::to_value(&(232)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(236)).unwrap(),
                                        serde_json::to_value(&(72)).unwrap(),
                                        serde_json::to_value(&(153)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(249)).unwrap(),
                                        serde_json::to_value(&(168)).unwrap(),
                                        serde_json::to_value(&(212)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("forest").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("フォレスト")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(238)).unwrap(),
                                        serde_json::to_value(&(250)).unwrap(),
                                        serde_json::to_value(&(242)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(36)).unwrap(),
                                        serde_json::to_value(&(64)).unwrap(),
                                        serde_json::to_value(&(48)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(128)).unwrap(),
                                        serde_json::to_value(&(160)).unwrap(),
                                        serde_json::to_value(&(140)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(204)).unwrap(),
                                        serde_json::to_value(&(238)).unwrap(),
                                        serde_json::to_value(&(216)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(22)).unwrap(),
                                        serde_json::to_value(&(163)).unwrap(),
                                        serde_json::to_value(&(74)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(134)).unwrap(),
                                        serde_json::to_value(&(239)).unwrap(),
                                        serde_json::to_value(&(172)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sunset").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("サンセット")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(255)).unwrap(),
                                        serde_json::to_value(&(246)).unwrap(),
                                        serde_json::to_value(&(232)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(84)).unwrap(),
                                        serde_json::to_value(&(52)).unwrap(),
                                        serde_json::to_value(&(32)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(176)).unwrap(),
                                        serde_json::to_value(&(142)).unwrap(),
                                        serde_json::to_value(&(110)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(250)).unwrap(),
                                        serde_json::to_value(&(224)).unwrap(),
                                        serde_json::to_value(&(186)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(234)).unwrap(),
                                        serde_json::to_value(&(88)).unwrap(),
                                        serde_json::to_value(&(12)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(253)).unwrap(),
                                        serde_json::to_value(&(186)).unwrap(),
                                        serde_json::to_value(&(116)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("midnight").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("label").to_string(),
                                serde_json::to_value(&("ミッドナイト")).unwrap(),
                            ),
                            (
                                ("bg").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(32)).unwrap(),
                                        serde_json::to_value(&(36)).unwrap(),
                                        serde_json::to_value(&(48)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ink").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(238)).unwrap(),
                                        serde_json::to_value(&(241)).unwrap(),
                                        serde_json::to_value(&(248)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("mute").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(150)).unwrap(),
                                        serde_json::to_value(&(158)).unwrap(),
                                        serde_json::to_value(&(176)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("line").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(62)).unwrap(),
                                        serde_json::to_value(&(70)).unwrap(),
                                        serde_json::to_value(&(90)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("accent").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(129)).unwrap(),
                                        serde_json::to_value(&(160)).unwrap(),
                                        serde_json::to_value(&(255)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("ring").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(&(96)).unwrap(),
                                        serde_json::to_value(&(118)).unwrap(),
                                        serde_json::to_value(&(178)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const DEFAULT_THEME: &str = "default";

pub fn palette(theme: Option<String>) -> Value {
    {
        let __v = (__get(&__data_THEMES(), &{
            let __v = (theme).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "".to_string()
            }
        }))
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            (__data_THEMES())
                .get(DEFAULT_THEME)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", DEFAULT_THEME)))
                .clone()
        }
    }
}

pub fn theme_label(theme: Option<String>) -> String {
    __str_of(
        &((palette(theme))
            .get("label")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "label")))
            .clone()),
    )
}

pub fn next_theme(current: Option<String>) -> String {
    let mut keys = {
        let __v = (__data_THEMES());
        let mut __items: Vec<Value> = Vec::new();
        if let Some(__o) = __v.as_object() {
            __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
        } else if let Some(__a) = __v.as_array() {
            __items = __a.clone();
        } else if let Some(__s) = __v.as_str() {
            __items = __s
                .chars()
                .map(|__c| Value::String(__c.to_string()))
                .collect();
        }
        __items.into_iter()
    }
    .collect::<Vec<_>>();
    if !keys.contains(&(serde_json::to_value(&((current).unwrap())).unwrap())) {
        return __str_of(
            &(if ((keys).len() as i64) > 1 {
                __str_of(&(__xlate_index(&keys, 1 as i64)))
            } else {
                DEFAULT_THEME.to_string()
            }),
        );
    }
    __str_of(
        &(__xlate_index(
            &keys,
            __pymod(
                {
                    let __v = serde_json::to_value(&((current).unwrap())).unwrap();
                    match keys.iter().position(|__x| __x == &__v) {
                        Some(__p) => __p as i64,
                        None => __xlate_raise("ValueError", "value is not in list".to_string()),
                    }
                } + 1,
                ((keys).len() as i64),
            ) as i64,
        )),
    )
}

pub fn get_theme(user_id: i64) -> String {
    let mut value = __get(
        &__global__store().lock().unwrap().clone().load_local(),
        &format!("{}", user_id),
    );
    if (value.is_object()) {
        let mut theme = __get(&value, "theme");
        if __data_THEMES().get(&theme).is_some() {
            return theme;
        }
    }
    DEFAULT_THEME.to_string()
}

pub async fn set_theme(user_id: i64, mut theme: String) -> String {
    if !__data_THEMES().get(&theme).is_some() {
        theme = DEFAULT_THEME.to_string();
    }
    if theme.as_str() == DEFAULT_THEME {
        (__global__store()
            .lock()
            .unwrap()
            .clone()
            .delete(format!("{}", user_id), true))
        .await;
    } else {
        (__global__store().lock().unwrap().clone().set(
            format!("{}", user_id),
            &(serde_json::Value::Object(
                vec![(
                    ("theme").to_string(),
                    serde_json::to_value(&(theme)).unwrap(),
                )]
                .into_iter()
                .collect(),
            )),
            true,
        ))
        .await;
    }
    theme
}

// UNIMPLEMENTED: function `set_store_for_tests` has unannotated parameter(s): store (core/general/exp/levelup_card.py:84:0)

fn main() {}
