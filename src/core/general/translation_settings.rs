//! User-scoped automatic message translation settings.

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

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::guild_settings::get_store as get_guild_store;

pub use crate::core::general::libretranslate::LibreTranslateClient;

pub use crate::core::support::storage::KVStore;

pub const TRANSLATION_NAMESPACE: &str = "translation_preferences";

pub fn __data__store() -> &'static KVStore {
    static DATA: std::sync::OnceLock<KVStore> = std::sync::OnceLock::new();
    DATA.get_or_init(|| todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))
}

pub async fn ensure_loaded() {
    (__data__store().load_all()).await;
}

pub fn normalize_source_locale(mut value: &Value) -> String {
    value = __xlate_index(
        &__str_of(&{
            let __v = (value).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("auto").to_string())
            }
        })
        .to_lowercase()
        .replace(&"-", &"_")
        .split(&"_")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>(),
        0 as i64,
    );
    __str_of(
        &(if SOURCE_LOCALES.contains(&value) {
            (value).clone()
        } else {
            serde_json::Value::String(("auto").to_string())
        }),
    )
}

pub fn translation_settings(
    user_id: i64,
    guild_id: Option<i64>,
    mut store: Option<__XlateNamespace>,
) -> Value {
    store = {
        let __v = (store).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            __data__store()
        }
    };
    if hasattr(store, "get") {
        let mut raw = store.get(
            format!("{}", user_id),
            serde_json::Value::Object(vec![].into_iter().collect()),
        );
    } else {
        let mut raw = store.load_local().get(
            format!("{}", user_id),
            serde_json::Value::Object(vec![].into_iter().collect()),
        );
    }
    if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
        let mut raw = serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut target = raw.get("target_locale") || raw.get("locale");
    if target.is_none() && guild_id.is_some() {
        target = crate::core::support::localization::localization::guild_locale(
            guild_id.unwrap(),
            get_guild_store(),
        );
    }
    serde_json::Value::Object(
        vec![
            (
                ("enabled").to_string(),
                serde_json::to_value(
                    &(if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
                        raw.get("enabled")
                    } else {
                        false
                    }),
                )
                .unwrap(),
            ),
            (
                ("source_locale").to_string(),
                serde_json::to_value(&(normalize_source_locale(raw.get("source_locale")))).unwrap(),
            ),
            (
                ("target_locale").to_string(),
                serde_json::to_value(
                    &(crate::core::support::localization::localization::normalize_locale(target)),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub async fn update_translation_settings(
    user_id: i64,
    enabled: Option<bool>,
    source_locale: Option<String>,
    target_locale: Option<String>,
) -> Value {
    let mut key = format!("{}", user_id);
    let mut current = __get(&__data__store().load_local(), &key);
    let mut values = if (current.is_object()) {
        serde_json::to_value(&(current)).unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Object(vec![].into_iter().collect())
    };
    if enabled.is_some() {
        // UNIMPLEMENTED: assignment target is unsupported (core/general/translation_settings.py:61:8)
    }
    if source_locale.is_some() {
        // UNIMPLEMENTED: assignment target is unsupported (core/general/translation_settings.py:63:8)
    }
    if target_locale.is_some() {
        // UNIMPLEMENTED: assignment target is unsupported (core/general/translation_settings.py:65:8)
    }
    (__data__store().set(key, values, true)).await;
    values
}

pub async fn translate_message(
    text: String,
    mut source_locale: String,
    mut target_locale: String,
    mut client: Option<crate::core::general::libretranslate::LibreTranslateClient>,
) -> String {
    if !({
        let _ = &text;
        true
    }) || !(!(text.trim().to_string()).is_empty())
    {
        return text;
    }
    source_locale = normalize_source_locale(&(serde_json::to_value(&(source_locale)).unwrap()));
    target_locale = crate::core::support::localization::localization::normalize_locale(
        &(serde_json::to_value(&(target_locale)).unwrap()),
    );
    if source_locale.as_str() != "auto" && source_locale == target_locale {
        return text;
    }
    client = Some({
        let __v = (client).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            LibreTranslateClient::new({ None }, { None }, 30.0)
        }
    });
    (client
        .clone()
        .unwrap()
        .translate(text, source_locale, target_locale, "text".to_string()))
    .await
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut SOURCE_LOCALES = {
            let __l = (("auto".to_string(),));
            let __r = (crate::core::support::localization::localization::SUPPORTED_LOCALES);
            (
                __l.0.clone(),
                __r.0.clone(),
                __r.1.clone(),
                __r.2.clone(),
                __r.3.clone(),
                __r.4.clone(),
                __r.5.clone(),
                __r.6.clone(),
                __r.7.clone(),
            )
        };
        let mut SOURCE_LOCALE_LABELS =
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
        let mut SOURCE_LOCALE_FLAGS =
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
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
