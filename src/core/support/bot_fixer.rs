//! BOT fixer の設定パネル。元は /support「モデレーション」から開く。
//!
//! パネル内に2つの設定エリアを持つ:
//! - ①AGOコマンド制限（core/support/command_control.py）
//! - ②他ボット制限（core/support/bot_control.py）

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}

// from __future__ import annotations (compile-time only)

pub use crate::core::support::common::*;

// project import `core.support` resolved via crate::

// project import `core.general` resolved via crate::

pub use crate::core::support::bot_control::BOT_CONTROL_SECTION;

pub use crate::core::support::messages::MANAGE_GUILD_REQUIRED;
pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

pub use crate::core::support::command_control::COMMAND_CONTROL_SECTION;
pub use crate::core::support::command_control::MODE_ALLOW;
pub use crate::core::support::command_control::MODE_DENY;
pub use crate::core::support::command_control::MODE_OFF;
pub use crate::core::support::command_control::SELF_ACTION_ID;

pub const PAGE_SIZE: i64 = 25;

pub fn __data_ROOTS() -> &'static (&str, &str, &str, &str, &str) {
    static DATA: std::sync::OnceLock<(&str, &str, &str, &str, &str)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| crate::core::general::action_registry::ROOT_ORDER)
}

pub fn __global__label_cache() -> &'static std::sync::Mutex<Option<HashMap<String, String>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<HashMap<String, String>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _action_labels() -> HashMap<String, String> {
    if __global__label_cache().lock().unwrap().clone().is_none() {
        *__global__label_cache().lock().unwrap() = Some(
            crate::core::general::action_registry::default_registry()
                .all()
                .iter()
                .map(|spec| (((*spec).id).clone(), ((*spec).label).clone()))
                .collect::<std::collections::HashMap<_, _>>(),
        );
        __global__label_cache()
            .lock()
            .unwrap()
            .clone()
            .update(crate::core::support::command_control::__data_MESSAGE_ONLY_ACTION_LABELS());
    }
    (__global__label_cache().lock().unwrap().clone()).unwrap()
}

pub fn _message_only_specs() -> Vec<Value> {
    crate::core::support::command_control::__data_MESSAGE_ONLY_ACTION_LABELS()
        .as_object()
        .unwrap()
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<(String, serde_json::Value)>>()
        .iter()
        .filter_map(|__comp_item| {
            let (action_id, label) = __comp_item.clone();
            Some(crate::core::general::action_registry::make_action(
                "general".to_string(),
                __xlate_index(
                    &{
                        let __m = 1;
                        if __m < 0 {
                            action_id
                                .split(&":")
                                .map(|__s| __s.to_string())
                                .collect::<Vec<String>>()
                        } else {
                            action_id
                                .splitn((__m + 1) as usize, &":")
                                .map(|__s| __s.to_string())
                                .collect::<Vec<String>>()
                        }
                    },
                    1 as i64,
                ),
                __str_of(&(label)),
                "message_trigger".to_string(),
                "メッセージ発動".to_string(),
                HashMap::from([
                    (
                        "description".to_string(),
                        serde_json::Value::String(
                            ("メッセージをきっかけに発動する機能").to_string(),
                        ),
                    ),
                    (
                        "surfaces".to_string(),
                        serde_json::to_value(
                            &(std::collections::HashSet::from(["panel".to_string()])
                                .iter()
                                .cloned()
                                .collect::<std::collections::HashSet<_>>()),
                        )
                        .unwrap(),
                    ),
                ]),
            ))
        })
        .collect::<Vec<_>>()
}

pub fn _actions_of_root(root: String) -> Vec<Value> {
    let mut specs = crate::core::general::action_registry::default_registry()
        .by_root(root)
        .iter()
        .filter(|spec| {
            !crate::core::support::command_control::__data_SELF_ACTION_IDS().contains(&(**spec).id)
        })
        .map(|spec| (*spec).clone())
        .collect::<Vec<_>>();
    if root.as_str() == "general" {
        specs = (specs)
            .iter()
            .cloned()
            .chain((_message_only_specs()).iter().cloned())
            .collect::<Vec<_>>();
    }
    specs
}

// UNIMPLEMENTED: class _ModeButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:70:0)

// UNIMPLEMENTED: class _PurposeButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:85:0)

// UNIMPLEMENTED: class _PageButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:96:0)

// UNIMPLEMENTED: class _RootSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/bot_fixer.py:107:0)

// UNIMPLEMENTED: class _ActionSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/bot_fixer.py:125:0)

pub fn _parse_rate_values(
    raw_count: String,
    raw_minutes: String,
) -> (Option<(i64, i64, i64)>, Option<String>) {
    let mut count: i64 = 0i64;
    let mut minutes: i64 = 0i64;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<(Option<(i64, i64, i64)>, Option<String>)> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<(Option<(i64, i64, i64)>, Option<String>)> {
                count = __xlate_parse_int(&raw_count);
                minutes = __xlate_parse_int(&raw_minutes);
                None
            },
        ));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(Option<(i64, i64, i64)>, Option<String>)> {
                                return Some((
                                    { None },
                                    Some("回数と期間（分）は数字で入力してください。".to_string()),
                                ));
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    let mut window = minutes * 60;
    if !({
        let __cmp_4 = count;
        (1 <= __cmp_4) && (__cmp_4 <= crate::core::support::command_control::RATE_MAX_COUNT)
    }) || !({
        let __cmp_5 = window;
        (60 <= __cmp_5)
            && (__cmp_5 <= crate::core::support::command_control::__data_RATE_MAX_WINDOW_SECONDS())
    }) {
        return (
            { None },
            Some(format!(
                "回数は1〜{}、期間は1〜{}分で入力してください。",
                crate::core::support::command_control::RATE_MAX_COUNT,
                __floordiv(
                    crate::core::support::command_control::__data_RATE_MAX_WINDOW_SECONDS(),
                    60
                )
            )),
        );
    }
    (Some((count, minutes, window)), { None })
}

// UNIMPLEMENTED: class _RateModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/bot_fixer.py:171:0)

// UNIMPLEMENTED: class _AreaButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:200:0)

// UNIMPLEMENTED: class _BotUserSelect: inheritance from discord.ui.UserSelect is not supported in v1 (core/support/bot_fixer.py:216:0)

// UNIMPLEMENTED: class _BotChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/bot_fixer.py:233:0)

// UNIMPLEMENTED: class _BotRateButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:257:0)

// UNIMPLEMENTED: class _BotRemoveButton: inheritance from discord.ui.Button is not supported in v1 (core/support/bot_fixer.py:269:0)

// UNIMPLEMENTED: class _BotRateModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/bot_fixer.py:282:0)

// UNIMPLEMENTED: class BotFixerPanel: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/bot_fixer.py:315:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct BotFixerSupportMixin {}
impl BotFixerSupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `show_bot_fixer_settings` has unannotated parameter(s): interaction (core/support/bot_fixer.py:517:4)
    // UNIMPLEMENTED: decorator `@commands.Cog.listener("on_message")` is unsupported by default (core/support/bot_fixer.py:534:4)
    // UNIMPLEMENTED: function `on_message_bot_control` has unannotated parameter(s): message (core/support/bot_fixer.py:534:4)
}

fn main() {}
