//! 全コマンドのカタログ（JSON）を書き出す。Discord・DB API・外部サービスには接続しない。
//!
//!     python -m tools.export_commands              # 標準出力へ
//!     python -m tools.export_commands -o commands.json
//!
//! cogs/ の拡張をすべて、テストと同じようにオフラインで読み込み（ダミーのキー、ネットワークと
//! 外部コマンドの起動は禁止、作業フォルダは一時フォルダ）、core.help.help.command_catalog で JSON にする。
//! 読み込み中に cog が出すログは標準エラーへ回すので、標準出力には JSON だけが出る。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/export_commands.py:13:0)

// import asyncio (mapped)

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (tools/export_commands.py:15:0)

// UNIMPLEMENTED: import `importlib.util` has no Rust mapping (tools/export_commands.py:16:0)

// import json (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `socket` has no Rust mapping (tools/export_commands.py:19:0)

// import subprocess (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tools/export_commands.py:24:0)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        )
    })
}

pub const DUMMY_ENV: &[(&str, &str)] = &[
    ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
    ("BOT_API_KEY", "dummy-key"),
    ("GROQ_API_KEY", "dummy-key"),
    ("GEMINI_API_KEY", "dummy-key"),
];

pub const OPTIONAL_COGS: &[(&str, &str)] = &[("judgement", "needle")];

pub const SHARED_FILES: (&str, &str, &str, &str, &str) = (
    "Assets",
    "assets",
    "font.ttf",
    "model",
    "global_channels.json",
);

pub struct OfflineDBAPI {}
impl OfflineDBAPI {
    // UNIMPLEMENTED: function `__getattr__` has unannotated parameter(s): name (tools/export_commands.py:45:4)
    pub fn __call__(&self, args: Vec<Value>, kwargs: HashMap<String, Value>) -> OfflineDBAPI {
        self
    }
    pub fn execute(&self) -> _Result {
        _Result::new()
    }
}

pub struct _Result {}
impl _Result {
    fn __classvar_data() -> Vec<String> {
        static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| vec![]).clone()
    }
    pub const count: i64 = 0;
}

pub fn _blocked(args: Vec<Value>, kwargs: HashMap<String, Value>) {
    __xlate_raise(
        "OSError",
        format!(
            "{}",
            "export_commands: network and subprocesses are disabled"
        ),
    );
}

pub async fn _no_process(args: Vec<Value>, kwargs: HashMap<String, Value>) {
    __xlate_raise(
        "OSError",
        format!("{}", "export_commands: subprocesses are disabled"),
    );
}

// UNIMPLEMENTED: decorator `@contextlib.contextmanager` is unsupported by default (tools/export_commands.py:69:0)
pub fn offline_environment() {
    for (name, value) in DUMMY_ENV.iter() {
        {
            let __k = name.to_string();
            let __d = value.to_string();
            match std::env::var(&__k) {
                Ok(__v) => __v,
                Err(_) => {
                    std::env::set_var(&__k, &__d);
                    __d
                }
            }
        };
    }
    let mut offline = OfflineDBAPI::new();
    let mut previous_cwd = std::env::current_dir()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    // UNIMPLEMENTED: `with` context manager is unsupported (tools/export_commands.py:75:4)
}

// UNIMPLEMENTED: return type of `load_offline_bot` cannot be determined uniquely from its return statements (tools/export_commands.py:99:0)

// UNIMPLEMENTED: function export_catalog: return type annotation has no Rust equivalent in v1 (tools/export_commands.py:132:0)

// UNIMPLEMENTED: function `__py_main` has unannotated parameter(s): argv (tools/export_commands.py:147:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&__data_ROOT().to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        __xlate_raise("SystemExit", format!("{}", __py_main(())));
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
