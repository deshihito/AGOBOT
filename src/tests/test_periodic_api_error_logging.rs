//! 周期処理の API 接続エラーのログ衛生の回帰テスト。
//!
//! Bot 自前 API は api/ を含むデプロイのたびに再起動されるため、周期処理が
//! その瞬間に API を叩くと接続不可（APIError code=API_CONNECTION_ERROR）に
//! なる。これは想定内・自己回復（次周期で再試行）なので、ERROR+traceback
//! ではなく WARNING 1行で残す。それ以外の失敗は従来どおり ERROR+traceback。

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

// import logging (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_periodic_api_error_logging.py:11:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_periodic_api_error_logging.py:12:0)

pub use crate::core::game::rta::worker::WorkerMixin;

// UNIMPLEMENTED: project import `core.game.seizon.cog` has unresolved symbol(s): FujoSurvival (tests/test_periodic_api_error_logging.py:15:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::api_client::is_connection_error;
pub use crate::core::support::api_client::APIError;

// UNIMPLEMENTED: project import `core.support.public_ranking.cog` has unresolved symbol(s): PublicRankingCog (tests/test_periodic_api_error_logging.py:18:0)

// UNIMPLEMENTED: function `_single_record` has unannotated parameter(s): cm (tests/test_periodic_api_error_logging.py:24:0)

// UNIMPLEMENTED: class IsConnectionErrorTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:29:0)

// UNIMPLEMENTED: class _Worker: inheritance from WorkerMixin is not supported in v1 (tests/test_periodic_api_error_logging.py:47:0)

// UNIMPLEMENTED: function _make_worker: return type annotation has no Rust equivalent in v1 (tests/test_periodic_api_error_logging.py:51:0)

// UNIMPLEMENTED: class ReminderWorkerLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:59:0)

pub fn _make_fujo(error: BaseException) -> FujoSurvival {
    let mut cog = FujoSurvival.__new__(FujoSurvival);
    cog.bot = __XlateNamespace::new(vec![("get_user".to_string(), serde_json::json!(|uid| ()))]);
    cog.users = serde_json::json!({});
    cog.users_loaded = true;
    cog._ensure_users = AsyncMock();
    cog
}

// UNIMPLEMENTED: class SeizonLoopLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:95:0)

// UNIMPLEMENTED: class PublicRankingLoggingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_periodic_api_error_logging.py:129:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CONN_ERROR =
            APIError::new("自前DB APIに接続できません", "API_CONNECTION_ERROR", ());
        let mut OTHER_API_ERROR = APIError::new("DB API request failed", "TABLE_NOT_FOUND", 404);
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
