//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

use std::collections::HashSet;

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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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

// import base64 (mapped)

// import io (mapped)

// UNIMPLEMENTED: import `mimetypes` has no Rust mapping (core/general/ai/ai_input.py:6:0)

// import zipfile (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/ai/ai_input.py:8:0)

// typing import (Any) (erased)

pub fn __data_MAX_ATTACHMENT_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 8 * 1024 * 1024)
}

pub fn __data_MAX_TOTAL_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 12 * 1024 * 1024)
}

pub const MAX_TEXT_CHARS: i64 = 24000;

pub const MAX_ATTACHMENTS: i64 = 4;

pub fn __data_IMAGE_TYPES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "image/jpeg".to_string(),
            "image/png".to_string(),
            "image/webp".to_string(),
        ])
    })
}

pub fn __data_TEXT_EXTENSIONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            ".txt".to_string(),
            ".md".to_string(),
            ".csv".to_string(),
            ".tsv".to_string(),
            ".json".to_string(),
            ".jsonl".to_string(),
            ".xml".to_string(),
            ".yaml".to_string(),
            ".yml".to_string(),
            ".log".to_string(),
            ".py".to_string(),
            ".js".to_string(),
            ".ts".to_string(),
            ".tsx".to_string(),
            ".jsx".to_string(),
            ".html".to_string(),
            ".css".to_string(),
            ".sql".to_string(),
            ".toml".to_string(),
            ".ini".to_string(),
            ".sh".to_string(),
            ".java".to_string(),
            ".c".to_string(),
            ".h".to_string(),
            ".cpp".to_string(),
            ".rs".to_string(),
            ".go".to_string(),
        ])
    })
}

pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

pub const IMAGE_UNSUPPORTED_MESSAGE: &str =
    "選択中のモデルは画像入力に対応していません。画像対応モデルを選んでください。";

#[derive(Clone, Debug, serde::Serialize)]
pub struct AttachmentInputError {
    pub message: String,
}
impl AttachmentInputError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for AttachmentInputError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn attachment_mime(attachment: &Value) -> String {
    let mut content_type = __xlate_index(
        &{
            let __m = 1;
            if __m < 0 {
                {
                    let __v = (attachment
                        .get("content_type")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(())).unwrap()))
                    .clone();
                    if {
                        let _ = (__v);
                        false
                    } {
                        __v
                    } else {
                        ""
                    }
                }
                .split(&";")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()
            } else {
                {
                    let __v = (attachment
                        .get("content_type")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(())).unwrap()))
                    .clone();
                    if {
                        let _ = (__v);
                        false
                    } {
                        __v
                    } else {
                        ""
                    }
                }
                .splitn((__m + 1) as usize, &";")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()
            }
        },
        0 as i64,
    )
    .to_lowercase();
    if !(content_type).is_empty() {
        return content_type;
    }
    mimetypes.guess_type(
        attachment
            .get("filename")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()),
    )[0 as usize]
        || !("application/octet-stream").is_empty()
}

pub fn has_image_attachment(attachments: Vec<Value>) -> bool {
    attachments
        .iter()
        .any(|item| attachment_mime(&(*item)).starts_with(&"image/"))
}

// UNIMPLEMENTED: function build_user_content: return type annotation has no Rust equivalent in v1 (core/general/ai/ai_input.py:43:0)

fn main() {}
