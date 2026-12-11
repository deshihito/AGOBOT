//! コメントガチャの /support 設定（サーバー単位の制限）のテスト。
//!
//! - 設定の正規化（既定・不正値・重複・上限）
//! - レジストリ登録（support:commentgacha、automation、AI 代理実行なし）
//! - dispatch が設定パネルへ届くこと
//! - Cog の判定（無効・発動チャンネル制限・掘り返し元制限・クールダウン）
//! - パネルの保存が GuildSettings に書かれること

use std::path::PathBuf;

use serde_json::Value;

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
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}

// from __future__ import annotations (compile-time only)

// import os (mapped)

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_commentgacha_settings.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_commentgacha_settings.py:15:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_commentgacha_settings.py:21:0)

// project import `cogs.support` resolved via crate::

// project import `core.general.commentgacha` resolved via crate::

// UNIMPLEMENTED: project import `core.general.commentgacha.cog` has unresolved symbol(s): CommentGachaCog (tests/test_commentgacha_settings.py:27:0)

// UNIMPLEMENTED: class NormalizeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_commentgacha_settings.py:32:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_commentgacha_settings.py:86:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_commentgacha_settings.py:107:0)

// UNIMPLEMENTED: function `make_author` has unannotated parameter(s): name, bot, user_id (tests/test_commentgacha_settings.py:130:0)

// UNIMPLEMENTED: class FakeWebhook: field `send` has no usable type annotation (from the __init__ parameter) (tests/test_commentgacha_settings.py:137:0)

// UNIMPLEMENTED: class FakeChannel: field `_messages` has no usable type annotation (from the __init__ parameter) (tests/test_commentgacha_settings.py:142:0)

// UNIMPLEMENTED: function `hist_message` has unannotated parameter(s): msg_id, content, author (tests/test_commentgacha_settings.py:177:0)

pub fn make_guild(channels: Vec<Value>) -> __XlateNamespace {
    __XlateNamespace::new(vec![
        ("id".to_string(), serde_json::json!(1)),
        (
            "me".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(5)
            )])),
        ),
        (
            "text_channels".to_string(),
            serde_json::json!(channels.iter().cloned().collect::<Vec<_>>()),
        ),
        ("threads".to_string(), serde_json::json!(vec![])),
    ])
}

// UNIMPLEMENTED: class FakeMessage: field `guild` has no usable type annotation (from the __init__ parameter) (tests/test_commentgacha_settings.py:191:0)

// UNIMPLEMENTED: return type of `settings_dict` cannot be determined uniquely from its return statements (tests/test_commentgacha_settings.py:201:0)

// UNIMPLEMENTED: class CogSettingsGateTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_commentgacha_settings.py:207:0)

pub struct FakeKV {
    pub remote: Value,
}
impl FakeKV {
    pub fn new() -> Self {
        Self {
            remote: serde_json::json!({}),
        }
    }
    pub fn load_local(&self) -> Value {
        serde_json::json!({})
    }
    // UNIMPLEMENTED: return type of `load_all` cannot be determined uniquely from its return statements (tests/test_commentgacha_settings.py:283:4)
    // UNIMPLEMENTED: function `load_one` has unannotated parameter(s): key (tests/test_commentgacha_settings.py:286:4)
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value, wait (tests/test_commentgacha_settings.py:289:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key, wait (tests/test_commentgacha_settings.py:292:4)
}

// UNIMPLEMENTED: class PanelTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_commentgacha_settings.py:296:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !Vec::<String>::new().contains(&ROOT) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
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
