//! 人狼のレート（jinrou_ratings）の更新とランキング表示のテスト。Supabase は偽物。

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

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_jinrou_rating.py:4:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_jinrou_rating.py:6:0)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_jinrou_rating.py:13:0)

// project import `core.game.jinrou.entry` resolved via crate::

pub struct FakeQuery {}
impl FakeQuery {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): db, table (tests/test_jinrou_rating.py:18:4)
    pub fn select(&self, _: Vec<Value>) -> FakeQuery {
        self.op = "select";
        self
    }
    // UNIMPLEMENTED: function `insert` has unannotated parameter(s): values (tests/test_jinrou_rating.py:24:4)
    // UNIMPLEMENTED: function `update` has unannotated parameter(s): values (tests/test_jinrou_rating.py:27:4)
    // UNIMPLEMENTED: function `eq` has unannotated parameter(s): col, val (tests/test_jinrou_rating.py:30:4)
    // UNIMPLEMENTED: function `order` has unannotated parameter(s): col, desc (tests/test_jinrou_rating.py:33:4)
    // UNIMPLEMENTED: function `limit` has unannotated parameter(s): n (tests/test_jinrou_rating.py:36:4)
    pub fn execute(&self) -> __XlateNamespace {
        let mut rows = self.db.rows;
        let mut r#match = rows
            .into_iter()
            .filter(|r| self.filters.items().into_iter().all(|(k, v)| r.get(k) == v))
            .map(|r| r)
            .collect::<Vec<_>>();
        if self.op == "insert" {
            let mut row = todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
            rows.push(row);
            return __XlateNamespace::new(vec![("data".to_string(), serde_json::json!(vec![row]))]);
        }
        if self.op == "update" {
            for r in r#match {
                r.update(self.values);
            }
            return __XlateNamespace::new(vec![("data".to_string(), serde_json::json!(r#match))]);
        }
        if self.order_desc {
            let (mut col, mut desc) = self.order_desc;
            r#match = {
                let mut __v = r#match.clone();
                let __kf = |r| r[col];
                __v.sort_by(|__a, __b| {
                    __kf(__a)
                        .partial_cmp(&__kf(__b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                if desc {
                    __v.reverse();
                }
                __v
            };
        }
        __XlateNamespace::new(vec![("data".to_string(), serde_json::json!(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").into_iter().map(|r| dict(r)).collect::<Vec<_>>()))])
    }
}

// UNIMPLEMENTED: class FakeDB: field `rows` has no usable type annotation (from the __init__ parameter) (tests/test_jinrou_rating.py:56:0)

// UNIMPLEMENTED: function `game_with` has unannotated parameter(s): roles (tests/test_jinrou_rating.py:65:0)

// UNIMPLEMENTED: class RatingTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_rating.py:73:0)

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
        for p in (ROOT, ROOT.join("tests")).into_iter() {
            if !Vec::<String>::new().contains(&format!("{}", p)) {
                {
                    let _ = 0;
                    let _ = format!("{}", p);
                };
            }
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
