//! 機能数再編（support 55→81）の dispatch・preset・互換の固定テスト。

use std::collections::HashSet;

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

// import sys (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_split_dispatch.py:5:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support_split_dispatch.py:7:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES, SupportCog (tests/test_support_split_dispatch.py:13:0)

pub fn __data_NEW_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "bumprta_bump".to_string(),
            "bumprta_up".to_string(),
            "bumprta_vote".to_string(),
            "bumprta_takasumi".to_string(),
            "bumprta_dicoall".to_string(),
            "bumprta_dcafe".to_string(),
            "bumprta_sharkbot".to_string(),
            "bumprta_settings".to_string(),
            "sns_youtube".to_string(),
            "sns_x".to_string(),
            "sns_github".to_string(),
            "sns_rss".to_string(),
            "sns_youtube_live".to_string(),
            "bot_fixer_bots".to_string(),
            "bot_fixer_rates".to_string(),
            "muted_settings".to_string(),
            "ticket_types".to_string(),
            "ticket_transcript".to_string(),
            "ticket_assign".to_string(),
            "auth_questions".to_string(),
            "assist_reminder".to_string(),
            "assist_goodbye".to_string(),
            "globalchat_mod".to_string(),
            "tempvoice_panel".to_string(),
            "assist_embed_templates".to_string(),
            "assist_warning_escalation".to_string(),
            "assist_application_review".to_string(),
            "assist_events_link".to_string(),
            "levelup_card_theme".to_string(),
            "binjou_custom".to_string(),
            "quest_manual".to_string(),
            "news_notify".to_string(),
            "sokunuke_settings".to_string(),
            "worldbox_link".to_string(),
            "commentgacha".to_string(),
        ])
    })
}

pub fn __data_REMOVED_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "bumprta_status".to_string(),
            "bumprta_on".to_string(),
            "bumprta_off".to_string(),
            "bumprta_role".to_string(),
            "sns_notify".to_string(),
            "sokunuke_status".to_string(),
            "sokunuke_on".to_string(),
            "sokunuke_off".to_string(),
            "sokunuke_vc_on".to_string(),
            "sokunuke_vc_off".to_string(),
        ])
    })
}

pub fn make_interaction() -> __XlateNamespace {
    __XlateNamespace::new(vec![
        (
            "user".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("id".to_string(), serde_json::json!(42)),
                (
                    "guild_permissions".to_string(),
                    serde_json::json!(__XlateNamespace::new(vec![
                        ("administrator".to_string(), serde_json::json!(true)),
                        ("manage_guild".to_string(), serde_json::json!(true)),
                        ("manage_roles".to_string(), serde_json::json!(true)),
                        ("manage_channels".to_string(), serde_json::json!(true)),
                        ("manage_messages".to_string(), serde_json::json!(true))
                    ]))
                )
            ])),
        ),
        ("guild_id".to_string(), serde_json::json!(1)),
        (
            "guild".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(1)
            )])),
        ),
        (
            "channel".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(10)
            )])),
        ),
        (
            "message".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(99)
            )])),
        ),
        (
            "response".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("send_message".to_string(), serde_json::json!(AsyncMock())),
                ("is_done".to_string(), serde_json::json!(|| false))
            ])),
        ),
    ])
}

// UNIMPLEMENTED: function `make_cog` has unannotated parameter(s): cogs (tests/test_support_split_dispatch.py:46:0)

// UNIMPLEMENTED: class RegistryShapeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:51:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_split_dispatch.py:81:0)

// UNIMPLEMENTED: class PresetUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:200:0)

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
        if !Vec::<String>::new().contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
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
