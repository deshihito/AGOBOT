//! レベルアップ通知の送信先設定 (guild_settings "levelup_notify") のテスト。
//!
//! 仕様 (3状態):
//! - 未設定: オン扱いで、EXPが入った場所 (発言したチャンネル/いたVC) へ通知する。
//! - カスタムチャンネル設定時: そのチャンネルにのみ通知する。
//! - オフ (enabled=False): 一切通知しない。
//! - 指定チャンネルが削除済み/投稿不可なら、現行の送信先へフォールバックし、
//!   警告ログを残す (無言で行き先が変わらないようにする)。
//!
//! 送信経路は core/general/exp/levelup.py の _notify_levelup に集約されており、
//! チャットEXP / VC退室 / VC tick の3経路すべてがこれを通る。設定パネルは
//! core/support/levelup.py の LevelUpNotifyPanel (/support レベルアップ通知)。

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

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_levelup_notify.py:16:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_levelup_notify.py:17:0)

// project import `cogs.support` resolved via crate::

// project import `core.general.exp.levelup` resolved via crate::

// project import `core.support.levelup` resolved via crate::

pub use crate::core::general::exp::levelup::LevelUpMixin;
pub use crate::core::general::exp::levelup::LEVELUP_SECTION;
// UNIMPLEMENTED: project import `core.general.exp.levelup` has unresolved symbol(s): get_levelup_settings (tests/test_levelup_notify.py:22:0)

// UNIMPLEMENTED: project import `core.support.levelup` has unresolved symbol(s): LevelUpChannelSelect, LevelUpNotifyPanel, LevelUpResetChannelButton, LevelUpToggleButton (tests/test_levelup_notify.py:23:0)

pub const GUILD_ID: i64 = 100;

// UNIMPLEMENTED: class FakeStore: field `sections` has no usable type annotation (from the __init__ parameter) (tests/test_levelup_notify.py:33:0)

// UNIMPLEMENTED: function `fake_channel` has unannotated parameter(s): cid, view, send, attach (tests/test_levelup_notify.py:53:0)

// UNIMPLEMENTED: function `fake_guild` has unannotated parameter(s): channels (tests/test_levelup_notify.py:68:0)

pub fn fake_user() -> __XlateNamespace {
    __XlateNamespace::new(vec![
        ("id".to_string(), serde_json::json!(42)),
        ("mention".to_string(), serde_json::json!("<@42>")),
        ("display_name".to_string(), serde_json::json!("テスト")),
    ])
}

// UNIMPLEMENTED: function `store_with` has unannotated parameter(s): raw (tests/test_levelup_notify.py:81:0)

// UNIMPLEMENTED: class GetLevelupSettingsTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_levelup_notify.py:85:0)

// UNIMPLEMENTED: class NotifyLevelupRoutingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_levelup_notify.py:107:0)

pub fn fake_panel_interaction() -> __XlateNamespace {
    __XlateNamespace::new(vec![
        ("guild_id".to_string(), serde_json::json!(GUILD_ID)),
        ("guild".to_string(), serde_json::json!(())),
        (
            "user".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("id".to_string(), serde_json::json!(7)),
                (
                    "guild_permissions".to_string(),
                    serde_json::json!(__XlateNamespace::new(vec![
                        ("administrator".to_string(), serde_json::json!(false)),
                        ("manage_guild".to_string(), serde_json::json!(true))
                    ]))
                )
            ])),
        ),
        (
            "response".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![
                ("defer".to_string(), serde_json::json!(AsyncMock())),
                ("send_message".to_string(), serde_json::json!(AsyncMock()))
            ])),
        ),
        (
            "followup".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "send".to_string(),
                serde_json::json!(AsyncMock())
            )])),
        ),
    ])
}

// UNIMPLEMENTED: class LevelUpPanelTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_levelup_notify.py:199:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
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
