//! WORLD BOX の Discord チャンネル連携設定の純粋ロジック（discord 非依存）。
//!
//! 連携レコードは Web 側（web/lib/worldbox/chat-online.ts の
//! loadUnionChatSettings / storeUnionChatSettings）と同一の bot_kv
//! 名前空間 ``worldbox_union_settings``（キー = ギルド ID）に置き、
//! 保存形式も Web と厳密に一致させる:
//!
//!     {"mode": "global" | "channel" | "none",
//!      "channelId": "<17〜20桁の文字列>" | null,
//!      "updatedAt": <ミリ秒エポック>}
//!
//! を JSON 文字列化したもの。解釈規則は Web の parseUnionChatSettings
//! （および Bot ワーカー core/general/circulation/worldbox_discord.py の
//! parse_union_link）と揃える: mode "global" / "none" は channelId を
//! 持たず、mode "channel" は正しい形式の channelId が必須、旧形式
//! { chatChannelId } は mode "channel" として移行読込する。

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

// import json (mapped)

// import re (mapped)

// typing import (Any, Optional) (erased)

pub const UNION_SETTINGS_NS: &str = "worldbox_union_settings";

pub const NATIONS_NS: &str = "worldbox_nations";

pub const LINK_MODES: (&str, &str, &str) = ("global", "channel", "none");

// UNIMPLEMENTED: function `_as_dict` has unannotated parameter(s): raw (core/support/worldbox/link.py:33:0)

// UNIMPLEMENTED: function `is_channel_id` has unannotated parameter(s): value (core/support/worldbox/link.py:45:0)

// UNIMPLEMENTED: function `parse_union_link` has unannotated parameter(s): raw (core/support/worldbox/link.py:49:0)

// UNIMPLEMENTED: function `parse_union_events` has unannotated parameter(s): raw (core/support/worldbox/link.py:73:0)

pub fn build_union_settings_record(
    mode: String,
    channel_id: Option<String>,
    now_ms: i64,
    events: Option<bool>,
) -> String {
    if !LINK_MODES.contains(&mode) {
        __xlate_raise(
            "ValueError",
            format!("{}", format!("未知の連携モードです: {}", mode)),
        );
    }
    if mode.as_str() == "channel" {
        if !(is_channel_id(channel_id)) {
            __xlate_raise(
                "ValueError",
                format!("{}", "mode 'channel' には正しい形式の channelId が必要です"),
            );
        }
        let mut stored_id: Option<String> = channel_id;
    } else {
        let mut stored_id = ();
    }
    // UNIMPLEMENTED: annotated assignment `payload` has an unsupported type annotation (core/support/worldbox/link.py:98:4)
    if events == false {
        // UNIMPLEMENTED: assignment target is unsupported (core/support/worldbox/link.py:104:8)
    }
    serde_json::to_string(&payload).unwrap()
}

// UNIMPLEMENTED: function `parse_nation_guild_ids` has unannotated parameter(s): raw (core/support/worldbox/link.py:108:0)

// UNIMPLEMENTED: function `global_reuse_channel_id` has unannotated parameter(s): global_channel_ids (core/support/worldbox/link.py:122:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/worldbox/link.py:135:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _CHANNEL_ID_RE = re.compile("^\\d{17,20}$");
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
