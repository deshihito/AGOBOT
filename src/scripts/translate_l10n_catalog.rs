fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `concurrent.futures` has no Rust mapping (scripts/translate_l10n_catalog.py:3:0)

// UNIMPLEMENTED: import `openai` has no Rust mapping (scripts/translate_l10n_catalog.py:4:0)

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

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = pathlib
            .Path(std::path::PathBuf::from(file!()))
            .resolve()
            .parents[1 as usize];
        let mut SOURCE = __truediv((ROOT as f64), ("core/locales/ja_to_en_source.json" as f64));
        let mut OUTPUT = __truediv((ROOT as f64), ("core/locales/ja_to_en.json" as f64));
        let mut items = serde_json::from_str::<serde_json::Value>(&SOURCE.read_text()).unwrap();
        for (index, item) in items
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            item["id"] = serde_json::json!(index);
        }
        let mut batches = range(0, __len(&items), BATCH_SIZE)
            .into_iter()
            .map(|i| {
                items
                    .get(todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()
            })
            .collect();
        let mut merged = serde_json::json!({});
        // UNIMPLEMENTED: `with` context manager is unsupported (scripts/translate_l10n_catalog.py:79:0)
        let mut catalog = todo!("UNIMPLEMENTED: expression DictComp is not supported in v1");
        OUTPUT.write_text(format!(
            "{}{}",
            serde_json::to_string(&catalog).unwrap(),
            "\n"
        ));
        println!(
            "wrote {} translations to {}",
            (catalog.len() as i64),
            OUTPUT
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
