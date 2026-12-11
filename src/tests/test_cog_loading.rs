//! Discord に接続せずに cogs/ 配下の全拡張が読み込めるかを確認するテスト。
//!
//! 依存パッケージの書き忘れ、消えたファイルへの import、スラッシュコマンド名の重複を
//! 起動前に検出するためのもの。外部サービスのキーはダミー値を入れて読み込みだけを確かめる。

use std::collections::HashMap;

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}

// import asyncio (mapped)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tests/test_cog_loading.py:7:0)

// import os (mapped)

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_cog_loading.py:10:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_cog_loading.py:25:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_cog_loading.py:26:0)

pub fn _cog_modules() -> Vec<String> {
    {
        let mut __v = std::fs::read_dir(
            &std::path::PathBuf::from(&ROOT)
                .join(&"cogs")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap()
        .filter_map(|__e| __e.ok())
        .map(|__e| __e.file_name().to_string_lossy().into_owned())
        .collect::<Vec<String>>()
        .iter()
        .cloned()
        .filter(|name| name.ends_with(&".py") && !(name.starts_with(&"__")))
        .map(|name| {
            format!(
                "cogs.{}",
                __xlate_str_index(
                    &name,
                    todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64
                )
            )
        })
        .clone();
        __v.sort();
        __v
    }
}

// UNIMPLEMENTED: class CogLoadingTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_cog_loading.py:43:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&os.path.abspath(std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !sys.path.contains(&ROOT) {
            sys.path.insert(0, ROOT);
        }
        for (name, value) in HashMap::from([
            ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
            ("BOT_API_KEY", "dummy-key"),
            ("GROQ_API_KEY", "dummy-key"),
            ("GEMINI_API_KEY", "dummy-key"),
        ])
        .as_object()
        .unwrap()
        .iter()
        {
            os.environ.setdefault(name, value);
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
