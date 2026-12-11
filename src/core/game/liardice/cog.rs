//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）。
//!
//! 盤面表現: 状態は「各人の残りダイス数・現在の宣言・手番」だけで空間性が
//! ないため V2 構造化テキスト（判断は実装ログ参照）。自分のダイスは
//! ephemeral でのみ表示する。宣言は個数/値のセレクト、判定はボタン。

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/liardice/cog.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/liardice/cog.py:12:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, preview_notice_line (core/game/liardice/cog.py:15:0)

pub use crate::core::game::liardice::liardice::is_legal_raise;
// UNIMPLEMENTED: project import `core.game.liardice.liardice` has unresolved symbol(s): LiarDiceGame (core/game/liardice/cog.py:16:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.liardice.cog"))
}

pub const GAME_ID: &str = "liardice";

pub const RECRUIT_SECONDS: i64 = 60;

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 6;

pub const FACE_EMOJI: &[(i64, &str)] =
    &[(1, "⚀"), (2, "⚁"), (3, "⚂"), (4, "⚃"), (5, "⚄"), (6, "⚅")];

pub fn dice_text(dice: Vec<i64>) -> String {
    {
        let mut __v = dice.clone();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    }
    .iter()
    .cloned()
    .map(|d| {
        format!(
            "{}",
            FACE_EMOJI
                .iter()
                .find(|(__k, _)| *__k == d)
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", d)))
        )
    })
    .join(" ")
}

pub fn status_text(game: LiarDiceGame) -> String {
    let mut lines: Vec<String> = Vec::new();
    for uid in game.players {
        let mut count = game.dice_count[uid];
        let mut mark = if count <= 0 {
            "💀脱落"
        } else {
            format!("🎲×{}", count)
        };
        lines.push(format!("<@{}>: {}", uid, mark));
    }
    if game.bid.is_some() {
        let (mut count, mut face) = game.bid;
        lines.push(format!(
            "\n現在の宣言: <@{}> が「{}の目が{}個」",
            game.bidder, face, count
        ));
    } else {
        lines.push("\nまだ宣言がありません。".to_string());
    }
    if !(game.finished) {
        lines.push(format!("手番は <@{}> です。", game.current));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class BidView: inheritance from discord.ui.View is not supported in v1 (core/game/liardice/cog.py:49:0)

// UNIMPLEMENTED: class LiarDice: inheritance from commands.Cog is not supported in v1 (core/game/liardice/cog.py:91:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/liardice/cog.py:234:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register("liardice".to_string());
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
