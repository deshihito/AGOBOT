//! AGO WORLD BOX の Discord 連携（ディレクトリ公開＋受信リレー）ワーカー。
//!
//! ディレクトリ公開:
//!   国が存在する各ギルドについて、Bot が閲覧・送信できるテキストチャンネル
//!   一覧と、そのギルドのグローバルチャット連携チャンネルを bot_kv
//!   ``worldbox_discord_directory``（キー = ギルド ID）へ書く。Web はこの
//!   一覧から連携先を名前で選ばせる（チャンネル ID の手入力は廃止した）。
//!
//! 受信リレー（Discord → ゲーム内）:
//!   連携チャンネルへの通常ユーザー投稿をユニオン掲示（bot_kv
//!   ``worldbox_union_board``、キー ``union:<ギルドID>``）へ source
//!   "discord" で追加する。対象は「そのギルドの連携チャンネルへの直接
//!   投稿」のみ。グローバルチャット流用時も、他サーバーから横断リレー
//!   された分は webhook 投稿なので対象にならない。
//!   ループ防止: Bot 自身・webhook の投稿は拾わない。Bot が送信リレーで
//!   投稿した文面（``**名前**（WORLD BOX ユニオン）: 本文``）も拾わない。
//!
//! 書き込み・読み取りの失敗は警告ログのみでループを止めない。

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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any, Callable) (erased)

pub const DIRECTORY_NAMESPACE: &str = "worldbox_discord_directory";

pub const NATIONS_NAMESPACE: &str = "worldbox_nations";

pub const UNION_SETTINGS_NAMESPACE: &str = "worldbox_union_settings";

pub const UNION_BOARD_NAMESPACE: &str = "worldbox_union_board";

pub const DIRECTORY_INTERVAL_SECONDS: f64 = 300.0;

pub const MAX_CHANNELS: i64 = 100;

pub const BOARD_LIMIT: i64 = 50;

pub const TEXT_MAX: i64 = 120;

pub const NAME_MAX: i64 = 24;

pub const LINK_CACHE_SECONDS: f64 = 60.0;

pub fn _now_ms() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64)
}

// UNIMPLEMENTED: function `_as_obj` has unannotated parameter(s): raw (core/general/circulation/worldbox_discord.py:61:0)

// UNIMPLEMENTED: function `build_directory_entry` has unannotated parameter(s): channels, global_channel_ids (core/general/circulation/worldbox_discord.py:70:0)

// UNIMPLEMENTED: function `parse_nation_guild_ids` has unannotated parameter(s): raw (core/general/circulation/worldbox_discord.py:93:0)

// UNIMPLEMENTED: function `parse_union_link` has unannotated parameter(s): raw (core/general/circulation/worldbox_discord.py:104:0)

// UNIMPLEMENTED: function `parse_directory_entry` has unannotated parameter(s): raw (core/general/circulation/worldbox_discord.py:125:0)

// UNIMPLEMENTED: function `resolve_receive_channel_id` has unannotated parameter(s): directory (core/general/circulation/worldbox_discord.py:132:0)

pub fn is_relay_text(text: String) -> bool {
    _RELAY_FORMAT_RE.r#match({
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    })
}

pub fn sanitize_relay_text(text: String) -> String {
    if !(isinstance(text, str)) {
        return "".to_string();
    }
    let mut cleaned = text;
    for pattern in _MENTION_PATTERNS {
        cleaned = pattern.sub("", cleaned);
    }
    cleaned = cleaned
        .replace(&"@everyone", &"everyone")
        .replace(&"@here", &"here");
    cleaned = _CONTROL_RE.sub(" ", cleaned);
    cleaned = regex::Regex::new(&"\\s+")
        .unwrap()
        .replace_all(&cleaned, " ".as_str())
        .into_owned()
        .trim()
        .to_string();
    __xlate_slice_str(&cleaned, None, Some(TEXT_MAX as i64), None)
}

// UNIMPLEMENTED: function `parse_board` has unannotated parameter(s): raw (core/general/circulation/worldbox_discord.py:165:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/circulation/worldbox_discord.py:187:0)

// UNIMPLEMENTED: function `append_board_entry` has unannotated parameter(s): board, entry (core/general/circulation/worldbox_discord.py:205:0)

// UNIMPLEMENTED: class WorldBoxDiscordWorker: field `_directory_kv` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_discord.py:216:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.general.circulation.worldbox_discord");
        let mut BOARD_TTL_MS = 24 * 60 * 60 * 1000;
        let mut _CHANNEL_ID_RE = re.compile("^\\d{17,20}$");
        let mut _RELAY_FORMAT_RE = re.compile("^\\*\\*.+\\*\\*（WORLD BOX ユニオン）: ", re.DOTALL);
        let mut _MENTION_PATTERNS = vec![
            re.compile("<@!?\\d+>"),
            re.compile("<@&\\d+>"),
            re.compile("<#\\d+>"),
        ];
        let mut _CONTROL_RE = re.compile("[\\x00-\\x1f\\x7f]");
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
