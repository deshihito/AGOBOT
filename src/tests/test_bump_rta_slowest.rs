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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_bump_rta_slowest.py:1:0)

// import datetime (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_bump_rta_slowest.py:4:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): BumpRta (tests/test_bump_rta_slowest.py:6:0)

// UNIMPLEMENTED: class FakeResponse: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_bump_rta_slowest.py:11:0)

// UNIMPLEMENTED: class FakeQuery: field `filters` has no usable type annotation (from the __init__ parameter) (tests/test_bump_rta_slowest.py:16:0)

pub struct FakeRpcCall {}
impl FakeRpcCall {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): db, name, params (tests/test_bump_rta_slowest.py:58:4)
    // UNIMPLEMENTED: return type of `execute` cannot be determined uniquely from its return statements (tests/test_bump_rta_slowest.py:61:4)
}

// UNIMPLEMENTED: class FakeDb: field `tables` has no usable type annotation (from the __init__ parameter) (tests/test_bump_rta_slowest.py:65:0)

// UNIMPLEMENTED: function `make_cog` has unannotated parameter(s): db (tests/test_bump_rta_slowest.py:157:0)

// UNIMPLEMENTED: function `seed_pending` has unannotated parameter(s): db, bump_at, message_id, user_id (tests/test_bump_rta_slowest.py:168:0)

pub fn make_message() -> __XlateNamespace {
    __XlateNamespace::new(vec![
        ("id".to_string(), serde_json::json!(999)),
        (
            "guild".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(456)
            )])),
        ),
        (
            "channel".to_string(),
            serde_json::json!(__XlateNamespace::new(vec![(
                "id".to_string(),
                serde_json::json!(789)
            )])),
        ),
    ])
}

// UNIMPLEMENTED: class WorstRecordingTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bump_rta_slowest.py:180:0)

// UNIMPLEMENTED: function `make_interaction` has unannotated parameter(s): user_id (tests/test_bump_rta_slowest.py:213:0)

// UNIMPLEMENTED: function `board_rows` has unannotated parameter(s): cog (tests/test_bump_rta_slowest.py:222:0)

// UNIMPLEMENTED: function `board_embed` has unannotated parameter(s): cog (tests/test_bump_rta_slowest.py:228:0)

// UNIMPLEMENTED: class SlowestLeaderboardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bump_rta_slowest.py:235:0)

// UNIMPLEMENTED: class EntryBoardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_bump_rta_slowest.py:329:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut T0 = datetime(2026, 11, 1, 0, 0, 0);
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
