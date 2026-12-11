//! 神経衰弱: 裏向きのカード（ボタン）を 2 枚ずつめくって、同じ絵のペアを集めるゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「神経衰弱」から募集する（GameHub が start_recruit を呼ぶ）。
//! - カードは 24 枚（12 ペア）。Discord の 1 メッセージのボタン上限 25 個に収まるよう 5・5・5・5・4 で並べる。
//! - 1〜6 人。参加順に手番。そろえば得点してもう一度、外れたら少し見せてから裏に戻して次の人へ。
//! - 手番の時間切れでは core/autoplay.take_idle_turn で代わりにめくる（サーバー設定でオフなら手番を飛ばす）。
//! - 全部そろったら、ペアの数が一番多い人の勝ち（同点は全員勝ち）。
//!   勝利数は core/game/hub/party_ranking.py に記録する（2 人以上の勝負のときだけ。ひとり遊びは数えない）。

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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/shinkei/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/shinkei/cog.py:17:0)

pub use crate::core::support::emojis::strip_leading_clock;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.shinkei.cog"))
}

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/shinkei/cog.py:22:0)

// project import `core.game.hub` resolved via crate::

pub const GAME_ID: &str = "shinkei";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const REVEAL_SECONDS: i64 = 2;

pub const MIN_PLAYERS: i64 = 1;

pub const MAX_PLAYERS: i64 = 6;

pub const PAIRS: i64 = 12;

pub const ROW_SIZES: (i64, i64, i64, i64, i64) = (5, 5, 5, 5, 4);

pub const BACK: &str = "?";

// UNIMPLEMENTED: function `deal` has unannotated parameter(s): rng (core/game/shinkei/cog.py:40:0)

pub fn row_of(index: i64) -> i64 {
    let mut total = 0;
    for (row, size) in ROW_SIZES
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        total += size;
        if index < total {
            return row;
        }
    }
    __xlate_raise("IndexError", format!("{}", index));
}

// UNIMPLEMENTED: class ShinkeiGame: field `cards` has no usable type annotation (from the __init__ parameter) (core/game/shinkei/cog.py:55:0)

// UNIMPLEMENTED: class CardButton: inheritance from discord.ui.Button is not supported in v1 (core/game/shinkei/cog.py:115:0)

// UNIMPLEMENTED: class BoardView: inheritance from GamePanelView is not supported in v1 (core/game/shinkei/cog.py:131:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/shinkei/cog.py:153:0)

// UNIMPLEMENTED: class Shinkei: inheritance from commands.Cog is not supported in v1 (core/game/shinkei/cog.py:177:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/shinkei/cog.py:442:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut SYMBOLS = "ABCDEFGHIJKL"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>();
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
