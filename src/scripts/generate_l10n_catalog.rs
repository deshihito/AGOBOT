//! Extract Japanese string literals and translate them into an English catalog.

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

// UNIMPLEMENTED: import `ast` has no Rust mapping (scripts/generate_l10n_catalog.py:4:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = pathlib
            .Path(std::path::PathBuf::from(file!()))
            .resolve()
            .parents[1 as usize];
        let mut OUT = __truediv(
            (__truediv(
                (__truediv((ROOT as f64), ("core" as f64)) as f64),
                ("locales" as f64),
            ) as f64),
            ("ja_to_en_source.json" as f64),
        );
        // UNIMPLEMENTED: annotated assignment `values` has an unsupported type annotation (scripts/generate_l10n_catalog.py:9:0)
        for folder in (
            __truediv((ROOT as f64), ("cogs" as f64)),
            __truediv((ROOT as f64), ("core" as f64)),
        ) {
            for path in folder.rglob("*.py") {
                // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (scripts/generate_l10n_catalog.py:12:8)
                for node in ast.walk(tree) {
                    if !(isinstance(node, ast.Constant)) || !(node.value.is_string()) {
                        continue;
                    }
                    let mut value = node.value;
                    if !(regex::Regex::new(&"[ぁ-んァ-ン一-龥]")
                        .unwrap()
                        .is_match(&value))
                        || !(value.strip())
                    {
                        continue;
                    }
                    if ((value).len() as i64) > 500
                        || value.startswith((
                            "http://", "https://", "SELECT ", "INSERT ", "UPDATE ", "CREATE ",
                            "ALTER ",
                        ))
                    {
                        continue;
                    }
                    let mut entry = values.setdefault(
                        value,
                        serde_json::json!({ "text": value, "locations": vec![] }),
                    );
                    let mut locations = entry["locations"];
                    if !(locations.is_array()) {
                        __xlate_raise("AssertionError", String::new());
                    }
                    if ((locations).len() as i64) < 5 {
                        locations.push(format!("{}:{}", path.relative_to(ROOT), node.lineno));
                    }
                }
            }
        }
        OUT.parent.mkdir();
        OUT.write_text(format!(
            "{}{}",
            serde_json::to_string(&values.values().into_iter().collect::<Vec<_>>()).unwrap(),
            "\n"
        ));
        println!(
            "wrote {} source strings to {}",
            ((values).len() as i64),
            OUT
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
