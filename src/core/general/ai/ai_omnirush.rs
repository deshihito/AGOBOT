//! OmniRush CLIを限定的なチャット経路として呼び出す。

use std::collections::HashMap;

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

// import asyncio (mapped)

// import os (mapped)

// import pathlib (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `shutil` has no Rust mapping (core/general/ai/ai_omnirush.py:8:0)

// import tempfile (mapped)

pub const DEFAULT_CLI_TIMEOUT_SECONDS: i64 = 300;

pub const MIN_CLI_TIMEOUT_SECONDS: i64 = 30;

pub const MAX_CLI_TIMEOUT_SECONDS: i64 = 600;

pub const MAX_PROMPT_CHARS: i64 = 32000;

pub const MODEL_CHOICES: (&[(&str, &str)], &[(&str, &str)], &[(&str, &str)]) = (
    &[
        ("id", "omnirush::gpt-6-astra"),
        ("name", "OmniRush · GPT 6 Astra"),
    ],
    &[
        ("id", "omnirush::gpt-6.1-sol"),
        ("name", "OmniRush · GPT 6.1 Sol"),
    ],
    &[
        ("id", "omnirush::gpt-6-sol"),
        ("name", "OmniRush · GPT 6 Sol"),
    ],
);

pub const REASONING_EFFORTS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];

pub const _SYSTEM_INSTRUCTION: &str = "あなたはDiscord上の質問に答える日本語アシスタントです。簡潔かつ正確に回答してください。これは通常のチャットです。ファイルを読んだり変更したりせず、コマンドやツールを実行せず、質問文に直接回答してください。";

// UNIMPLEMENTED: class OmniRushError: inheritance from RuntimeError is not supported in v1 (core/general/ai/ai_omnirush.py:37:0)

// UNIMPLEMENTED: class OmniRushUnavailable: inheritance from OmniRushError is not supported in v1 (core/general/ai/ai_omnirush.py:41:0)

// UNIMPLEMENTED: class OmniRushLoginRequired: inheritance from OmniRushError is not supported in v1 (core/general/ai/ai_omnirush.py:45:0)

// UNIMPLEMENTED: class OmniRushBusy: inheritance from OmniRushError is not supported in v1 (core/general/ai/ai_omnirush.py:49:0)

pub fn cli_path() -> Option<String> {
    let mut configured = std::env::var(&"OMNIRUSH_CLI_PATH")
        .unwrap_or_else(|_| "".to_string())
        .trim()
        .to_string();
    if !configured.is_empty() {
        let mut expanded = os.path.abspath(os.path.expanduser(configured));
        if std::path::Path::new(&expanded).is_file() && os.access(expanded, os.X_OK) {
            return Some(expanded);
        }
        let mut found = shutil.which(configured);
        if found {
            return Some(found);
        }
        return None;
    }
    let mut found = shutil.which("omnirush");
    if found {
        return Some(found);
    }
    let mut home = Path.home();
    let mut candidates: Vec<Path> = vec![];
    let mut npm_prefix = std::env::var(&"NPM_CONFIG_PREFIX").ok().is_some()
        || std::env::var(&"npm_config_prefix").ok().is_some()
        || !format!("{}", __truediv((home as f64), (".npm-global" as f64)))
            .is_empty()
            .strip();
    if npm_prefix {
        candidates.push(__truediv(
            (__truediv(
                (std::path::PathBuf::from(npm_prefix).expanduser() as f64),
                ("bin" as f64),
            ) as f64),
            ("omnirush" as f64),
        ));
    }
    candidates.extend((
        std::path::PathBuf::from("/usr/local/bin/omnirush"),
        std::path::PathBuf::from("/usr/bin/omnirush"),
    ));
    let mut nvm_root = __truediv(
        (__truediv(
            (__truediv((home as f64), (".nvm" as f64)) as f64),
            ("versions" as f64),
        ) as f64),
        ("node" as f64),
    );
    candidates.extend(nvm_root.glob("*/bin/omnirush"));
    for candidate in candidates {
        if candidate.is_file() && os.access(candidate, os.X_OK) {
            return Some(format!("{}", candidate));
        }
    }
    None
}

pub fn model_choices() -> Vec<HashMap<String, String>> {
    if cli_path().is_some() {
        MODEL_CHOICES.into_iter().map(|item| dict(item)).collect()
    } else {
        vec![]
    }
}

pub fn supports_reasoning_efforts(model_id: String) -> Vec<String> {
    if MODEL_IDS.contains(&model_id) {
        REASONING_EFFORTS.copy()
    } else {
        vec![]
    }
}

pub fn model_name(model_id: Option<String>) -> String {
    MODEL_NAMES.get(model_id.is_some() || !"".is_empty(), "OmniRush")
}

pub fn cli_timeout_seconds() -> i64 {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (configured) escape into enclosing scope (core/general/ai/ai_omnirush.py:112:4)
    std::cmp::max(
        MIN_CLI_TIMEOUT_SECONDS,
        std::cmp::min(MAX_CLI_TIMEOUT_SECONDS, configured),
    )
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/ai/ai_omnirush.py:119:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut MODEL_IDS = serde_json::json!({ "omnirush::gpt-6-astra": (), "omnirush::gpt-6.1-sol": "gpt-6.1-sol", "omnirush::gpt-6-sol": "gpt-6-sol" });
        let mut MODEL_NAMES = todo!("UNIMPLEMENTED: expression DictComp is not supported in v1");
        let mut _request_lock = todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported");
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
