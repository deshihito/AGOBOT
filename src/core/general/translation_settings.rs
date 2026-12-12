//! User-scoped automatic message translation settings.

use serde_json::Value;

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

// typing import (Any) (erased)

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::guild_settings::get_store as get_guild_store;

pub use crate::core::general::libretranslate::LibreTranslateClient;

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/translation_settings.py:9:0)

pub const TRANSLATION_NAMESPACE: &str = "translation_preferences";

pub async fn ensure_loaded() {
    (_store.load_all()).await;
}

pub fn normalize_source_locale(value: &Value) -> String {
    value = __xlate_index(
        &format!("{}", {
            let __v = (value).clone();
            if __truthy(&__v) {
                __v
            } else {
                "auto"
            }
        })
        .to_lowercase()
        .replace(&"-", &"_")
        .split(&"_")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>(),
        0 as i64,
    );
    if SOURCE_LOCALES.contains(&value) {
        value
    } else {
        "auto"
    }
}

// UNIMPLEMENTED: function `translation_settings` has unannotated parameter(s): store (core/general/translation_settings.py:29:0)

pub async fn update_translation_settings(
    user_id: i64,
    enabled: Option<bool>,
    source_locale: Option<String>,
    target_locale: Option<String>,
) -> Value {
    let mut key = format!("{}", user_id);
    let mut current = _store.load_local().get(key);
    let mut values = if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        dict(current)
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
    (_store.set(key, values)).await;
    values
}

pub async fn translate_message(
    text: String,
    source_locale: String,
    target_locale: String,
    client: Option<LibreTranslateClient>,
) -> String {
    if !({
        let _ = &text;
        true
    }) || !(!(text.trim().to_string()).is_empty())
    {
        return text;
    }
    source_locale = normalize_source_locale(source_locale);
    target_locale =
        crate::core::support::localization::localization::normalize_locale(target_locale);
    if source_locale.as_str() != "auto" && source_locale == target_locale {
        return text;
    }
    client = {
        let __v = (client).clone();
        if __v.is_some() {
            __v
        } else {
            LibreTranslateClient::new(None, None, 30.0)
        }
    };
    (client.translate(text)).await
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut SOURCE_LOCALES = {
            let __l = (("auto",));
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
        let mut _store = KVStore(TRANSLATION_NAMESPACE);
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
