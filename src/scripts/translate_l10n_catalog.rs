use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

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
fn __xlate_slice_value(
    __v: &serde_json::Value,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> serde_json::Value {
    match __v {
        serde_json::Value::Array(__a) => serde_json::Value::Array(
            __xlate_slice_indices(__a.len() as i64, __lo, __hi, __step)
                .into_iter()
                .map(|__i| __a[__i].clone())
                .collect(),
        ),
        serde_json::Value::String(__s) => {
            serde_json::Value::String(__xlate_slice_str(__s, __lo, __hi, __step))
        }
        _ => __xlate_raise(
            "TypeError",
            "value is not subscriptable with a slice".to_string(),
        ),
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (scripts/translate_l10n_catalog.py:3:0)

// UNIMPLEMENTED: import `openai` has no Rust mapping (scripts/translate_l10n_catalog.py:4:0)

pub fn __data_SOURCE() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ROOT.join("core/locales/ja_to_en_source.json"))
}

pub fn __data_OUTPUT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ROOT.join("core/locales/ja_to_en.json"))
}

pub const MODEL: &str = "gpt-6-luna";

pub const BATCH_SIZE: i64 = 80;

pub const schema: &[(&str, &str)] = &[
    ("type", "json_schema"),
    (
        "json_schema",
        &[
            ("name", "translations"),
            ("strict", true),
            (
                "schema",
                &[
                    ("type", "object"),
                    ("additionalProperties", false),
                    (
                        "properties",
                        &[(
                            "translations",
                            &[
                                ("type", "array"),
                                (
                                    "items",
                                    &[
                                        ("type", "object"),
                                        ("additionalProperties", false),
                                        (
                                            "properties",
                                            &[
                                                ("id", &[("type", "integer")]),
                                                ("en", &[("type", "string")]),
                                            ],
                                        ),
                                        ("required", &["id", "en"]),
                                    ],
                                ),
                            ],
                        )],
                    ),
                    ("required", &["translations"]),
                ],
            ),
        ],
    ),
];

// UNIMPLEMENTED: function `translate` has unannotated parameter(s): batch (scripts/translate_l10n_catalog.py:43:0)

pub fn __data_catalog() -> &'static HashMap<Value, Value> {
    static DATA: std::sync::OnceLock<HashMap<Value, Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        {
            let __v = (items);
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
        .map(|item| {
            (
                (item)
                    .get("text")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
                    .clone(),
                (merged)
                    .get(
                        ((item)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone())
                        .as_str()
                        .unwrap_or(""),
                    )
                    .unwrap_or_else(|| {
                        __xlate_raise(
                            "KeyError",
                            format!(
                                "'{}'",
                                (item)
                                    .get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                        )
                    })
                    .clone(),
            )
        })
        .collect::<std::collections::HashMap<_, _>>()
    })
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &(pathlib
                .Path(std::path::PathBuf::from(file!()))
                .canonicalize()
                .unwrap_or_else(|_| {
                    pathlib
                        .Path(std::path::PathBuf::from(file!()))
                        .to_path_buf()
                })
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>()),
            1 as i64,
        );
        let mut items = serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(&__data_SOURCE()).unwrap(),
        )
        .unwrap();
        for (index, item) in {
            let __v = (items);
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
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            item["id"] = serde_json::to_value(&(index)).unwrap();
        }
        let mut batches = {
            let __start = 0;
            let __stop = __len(&items);
            let __step = BATCH_SIZE;
            if __step == 0 {
                __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string());
            }
            let mut __v = Vec::new();
            let mut __i = __start;
            while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) {
                __v.push(__i);
                __i += __step;
            }
            __v
        }
        .iter()
        .map(|i| {
            __xlate_slice_value(
                &items,
                Some((*i) as i64),
                Some((*i) + BATCH_SIZE as i64),
                None,
            )
        })
        .collect::<Vec<_>>();
        let mut merged = serde_json::Value::Object(vec![].into_iter().collect());
        // UNIMPLEMENTED: `with` context manager is unsupported (scripts/translate_l10n_catalog.py:79:0)
        {
            let __s = &format!(
                "{}{}",
                serde_json::to_string(&__data_catalog()).unwrap(),
                "\n"
            );
            std::fs::write(&__data_OUTPUT(), __s).unwrap();
            __s.chars().count() as i64
        };
        println!(
            "wrote {} translations to {}",
            ((__data_catalog()).len() as i64),
            __data_OUTPUT().display()
        );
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
