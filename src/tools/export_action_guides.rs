//! Web のコマンド解説（/commands）用の全アクション一覧（JSON）を書き出す。
//!
//!     python -m tools.export_action_guides              # 標準出力へ
//!     python -m tools.export_action_guides -o web/data/action-guides.json
//!
//! Bot 側レジストリ（core/general/action_registry.default_registry）を正として、
//! 全アクションの ID・表示名・所属ジャンルをそのまま書き出す。Web 側は
//! 手書きリストを持たず、この生成 JSON を描画する（＝機能の追加・削除・改名・
//! ジャンル移動がそのままサイトへ追従する）。
//!
//! デプロイ時は deploy/deploy-web.sh がビルド前にこのツールを実行して
//! web/data/action-guides.json を再生成する（tools.export_commands と同じ経路）。
//! リポジトリにコミットされた JSON とレジストリの一致は
//! tests/test_action_guides_export.py が固定する。
//!
//! Discord・DB API・外部サービスには接続しない（export_commands と同じ
//! オフライン環境で読み込む）。

use std::collections::HashMap;

use std::path::PathBuf;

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

// import argparse (mapped)

// import json (mapped)

// import sys (mapped)

// import pathlib (mapped)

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

pub fn _genre_meta(root: String) -> HashMap<String, (String, String)> {
    if root.as_str() == "general" {
        use crate::core::general::common::GENERAL_GENRES;
        return GENERAL_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "support" {
        use crate::core::support::common::SUPPORT_GENRES;
        return SUPPORT_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "vc" {
        use crate::core::vc::common::VOICE_GENRES;
        return VOICE_GENRES
            .iter()
            .map(|(__k, __v)| (__k.to_string(), __v.to_string()))
            .collect::<std::collections::HashMap<String, String>>();
    }
    if root.as_str() == "game" {
        return HashMap::from([(
            "games".to_string(),
            ("ゲーム一覧".to_string(), "".to_string()),
        )]);
    }
    HashMap::from([("help".to_string(), ("ヘルプ".to_string(), "".to_string()))])
}

pub fn _vc_genre_by_value() -> HashMap<String, String> {
    // UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): VOICE_ACTIONS_BY_GENRE (tools/export_action_guides.py:51:4)
    todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
}

// UNIMPLEMENTED: function build_action_guides: return type annotation has no Rust equivalent in v1 (tools/export_action_guides.py:60:0)

// UNIMPLEMENTED: function export_action_guides: return type annotation has no Rust equivalent in v1 (tools/export_action_guides.py:133:0)

// UNIMPLEMENTED: function `__py_main` has unannotated parameter(s): argv (tools/export_action_guides.py:140:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&(__data_ROOT().to_string_lossy().into_owned())) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        std::process::exit((__py_main(())) as i32);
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
