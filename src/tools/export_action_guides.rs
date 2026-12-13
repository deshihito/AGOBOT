//! Web のコマンド解説（/commands）用の全アクション一覧（JSON）を書き出す。
//!
//!     python -m tools.export_action_guides              # 標準出力へ
//!     python -m tools.export_action_guides -o web/data/action-guides.json
//!
//! Bot 側レジストリ（core/general/action_registry.default_registry）を正として、
//! 全アクションの ID・表示名・所属ジャンルをそのまま書き出す。Web 側は
//! 手書きリストを持たず、この生成 JSON を描画する（＝機能の追加・削除・改名・
//! ジャンル移動がそのままサイトへ追従する）。
//!
//! デプロイ時は deploy/deploy-web.sh がビルド前にこのツールを実行して
//! web/data/action-guides.json を再生成する（tools.export_commands と同じ経路）。
//! リポジトリにコミットされた JSON とレジストリの一致は
//! tests/test_action_guides_export.py が固定する。
//!
//! Discord・DB API・外部サービスには接続しない（export_commands と同じ
//! オフライン環境で読み込む）。

use std::collections::HashMap;

use std::path::PathBuf;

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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

// import argparse (mapped)

// import json (mapped)

// import sys (mapped)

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

pub fn _genre_meta(root: String) -> HashMap<String, (String, String)> {
    if root.as_str() == "general" {
        use crate::core::general::common::GENERAL_GENRES;
        return GENERAL_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "support" {
        use crate::core::support::common::SUPPORT_GENRES;
        return SUPPORT_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "vc" {
        use crate::core::vc::common::VOICE_GENRES;
        return VOICE_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "game" {
        return HashMap::from([(
            "games".to_string(),
            ("ゲーム一覧".to_string(), "".to_string()),
        )]);
    }
    HashMap::from([("help".to_string(), ("ヘルプ".to_string(), "".to_string()))])
}

pub fn _vc_genre_by_value() -> HashMap<String, String> {
    // UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): VOICE_ACTIONS_BY_GENRE (tools/export_action_guides.py:51:4)
    todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
}

pub fn build_action_guides() -> Value {
    // project import `core.game.hub.game_guides` resolved via crate::
    use crate::core::general::action_registry::default_registry;
    use crate::core::general::action_registry::ROOT_LABELS;
    use crate::core::general::action_registry::ROOT_ORDER;
    let mut registry = default_registry();
    let mut vc_genres = _vc_genre_by_value();
    let mut roots: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut counts: HashMap<String, i64> = HashMap::new();
    for root in {
        let __t = (ROOT_ORDER);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
        ]
        .into_iter()
    } {
        let mut meta = _genre_meta(root.to_string());
        let mut genres: Value = serde_json::Value::Object(vec![].into_iter().collect());
        for spec in registry.by_root(root.to_string()) {
            let mut genre_key: String = String::new();
            if root == "vc" {
                genre_key = vc_genres
                    .get(&spec.value)
                    .cloned()
                    .unwrap_or("vc".to_string());
            } else if root == "game" {
                genre_key = "games".to_string();
            } else if root == "help" {
                genre_key = "help".to_string();
            } else {
                genre_key = spec.genre;
            }
            let (mut genre_label, mut genre_desc) = meta
                .get(&genre_key)
                .cloned()
                .unwrap_or((spec.genre_label, "".to_string()));
            let mut genre = (genres)
                .as_object_mut()
                .unwrap()
                .entry(genre_key)
                .or_insert(serde_json::Value::Object(
                    vec![
                        (
                            ("key").to_string(),
                            serde_json::to_value(&(genre_key)).unwrap(),
                        ),
                        (
                            ("label").to_string(),
                            serde_json::to_value(&(genre_label)).unwrap(),
                        ),
                        (
                            ("description").to_string(),
                            serde_json::to_value(&(genre_desc)).unwrap(),
                        ),
                        (
                            ("functions").to_string(),
                            serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .clone();
            let mut description = spec.description;
            if !(!(description).is_empty()) || description == genre_desc {
                description = "".to_string();
            }
            let mut note = "";
            if root == "game" && spec.value.starts_with(&"game:") {
                let mut guide = {
                    let __v = (__get(
                        &crate::core::game::hub::game_guides::__global_GAME_GUIDES()
                            .lock()
                            .unwrap()
                            .clone(),
                        &__xlate_slice_str(
                            &spec.value,
                            Some((("game:").chars().count() as i64) as i64),
                            None,
                            None,
                        ),
                    ))
                    .clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                };
                description = __str_of(
                    &({
                        let __v = (__get(&guide, "summary")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(description)).unwrap()
                        }
                    }),
                );
                let mut players = {
                    let __v = (__get(&guide, "players")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("").to_string())
                    }
                };
                let mut duration = {
                    let __v = (__get(&guide, "duration")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("").to_string())
                    }
                };
                note = ({
                    let __t = ((players, duration));
                    vec![__t.0.clone(), __t.1.clone()].into_iter()
                }
                .filter(|part| __truthy(&(part)))
                .map(|part| part))
                .collect::<Vec<_>>()
                .join("／");
            }
            let mut entry = serde_json::Value::Object(
                vec![
                    (
                        ("id").to_string(),
                        serde_json::to_value(&(spec.id)).unwrap(),
                    ),
                    (
                        ("value").to_string(),
                        serde_json::to_value(&(spec.value)).unwrap(),
                    ),
                    (
                        ("title").to_string(),
                        serde_json::to_value(&(spec.label)).unwrap(),
                    ),
                    (
                        ("description").to_string(),
                        serde_json::to_value(&(description)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            );
            if !(note).is_empty() {
                entry["note"] = serde_json::to_value(&(note)).unwrap();
            }
            if (spec.permission)
                .as_ref()
                .is_some_and(|__x| !__x.is_empty())
            {
                entry["permission"] = serde_json::to_value(&(spec.permission)).unwrap();
            }
            (genre)
                .get("functions")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "functions")))
                .clone()
                .push(entry.clone());
        }
        counts.insert(
            root.to_string(),
            genres
                .as_object()
                .unwrap()
                .values()
                .map(|g| {
                    __len(
                        &(g).get("functions")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "functions"))
                            })
                            .clone(),
                    )
                })
                .sum::<i64>(),
        );
        let mut ordered = (meta)
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|key| genres.get(&key).is_some())
            .map(|key| {
                (genres)
                    .get(key.as_str())
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", key.as_str())))
                    .clone()
            })
            .collect::<Vec<_>>();
        ordered += genres
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (key, g) = __comp_item.clone();
                if !meta.contains_key(&key) {
                    Some(g)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        roots.push(serde_json::Value::Object(
            vec![
                (("root").to_string(), serde_json::to_value(&(root)).unwrap()),
                (
                    ("command").to_string(),
                    serde_json::to_value(
                        &(ROOT_LABELS
                            .iter()
                            .find(|(__k, _)| *__k == root)
                            .map(|(_, __v)| *__v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", root)))),
                    )
                    .unwrap(),
                ),
                (
                    ("genres").to_string(),
                    serde_json::to_value(&(ordered)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    serde_json::Value::Object(
        vec![
            (("version").to_string(), serde_json::to_value(&(1)).unwrap()),
            (
                ("total").to_string(),
                serde_json::to_value(
                    &(counts
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .iter()
                        .cloned()
                        .sum::<i64>()),
                )
                .unwrap(),
            ),
            (
                ("counts").to_string(),
                serde_json::to_value(&(counts)).unwrap(),
            ),
            (
                ("game_count").to_string(),
                serde_json::to_value(
                    &(__len(
                        &crate::core::game::hub::game_guides::__global_GAME_GUIDES()
                            .lock()
                            .unwrap()
                            .clone(),
                    )),
                )
                .unwrap(),
            ),
            (
                ("roots").to_string(),
                serde_json::to_value(&(roots)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn export_action_guides() -> Value {
    use crate::tools::export_commands::offline_environment;
    // UNIMPLEMENTED: `with` context manager is unsupported (tools/export_action_guides.py:136:4)
}

// UNIMPLEMENTED: function `__py_main` has unannotated parameter(s): argv (tools/export_action_guides.py:140:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&(__data_ROOT().to_string_lossy().into_owned())) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        std::process::exit((__py_main(())) as i32);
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
