//! 一時ログの15秒自動削除と、5大ルートパネルの失効時削除のテスト。
//!
//! - VC参加/退出・読み上げ開始/停止/1回読み上げのステータスログは
//!   delete_after=15 で送られること（チャンネルに残り続けない）。
//! - Responder が delete_after を ctx / interaction の両経路へ渡すこと。
//! - 5大ルートパネル（delete_message_on_timeout=True を立てたパネル）は
//!   PanelLayoutView のタイムアウト時にメッセージごと消えること。
//!   フラグのないパネルは従来どおり消えないこと。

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

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:11:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_transient_log_and_panel_autodelete.py:14:0)

pub use crate::core::support::legacy::TRANSIENT_LOG_DELETE_AFTER_SECONDS;
// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (tests/test_transient_log_and_panel_autodelete.py:16:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): PanelLayoutView, as_panel_v2, edit_panel_v2, track_panel_from_interaction (tests/test_transient_log_and_panel_autodelete.py:17:0)

// UNIMPLEMENTED: project import `core.vc.tts` has unresolved symbol(s): TTSCog (tests/test_transient_log_and_panel_autodelete.py:19:0)

pub use crate::core::vc::music::connection::ConnectionMixin;

// UNIMPLEMENTED: function `_ctx` has unannotated parameter(s): send_result (tests/test_transient_log_and_panel_autodelete.py:23:0)

// UNIMPLEMENTED: return type of `_tts_cog` cannot be determined uniquely from its return statements (tests/test_transient_log_and_panel_autodelete.py:34:0)

// UNIMPLEMENTED: class TransientLogDeleteAfterTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:46:0)

// UNIMPLEMENTED: class _FlaggedPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:111:0)

// UNIMPLEMENTED: class _PlainPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:121:0)

// UNIMPLEMENTED: class _OptOutPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:129:0)

// UNIMPLEMENTED: class _OwnTimeoutPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:139:0)

pub fn _message() -> __XlateNamespace {
    __XlateNamespace::new(vec![("delete".to_string(), serde_json::json!(AsyncMock()))])
}

// UNIMPLEMENTED: class RootPanelTimeoutDeleteTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_transient_log_and_panel_autodelete.py:154:0)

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
