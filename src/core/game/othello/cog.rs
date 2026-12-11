//! /game のオセロ（2人対戦、標準8x8ルール）。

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
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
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
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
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

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// import pathlib (mapped)

pub use crate::core::paths::asset_path;
// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH (core/game/othello/cog.py:7:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/othello/cog.py:9:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/othello/cog.py:10:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GAME_MSG_ONLY_CURRENT_PLAYER;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, board_image_panel (core/game/othello/cog.py:13:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/othello/cog.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.othello.cog"))
}

pub const GAME_ID: &str = "othello";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 60;

pub const BOARD_SIZE: i64 = 800;

pub const SELECT_PAGE_SIZE: i64 = 25;

// UNIMPLEMENTED: function `labelled_moves` has unannotated parameter(s): moves (core/game/othello/cog.py:32:0)

// UNIMPLEMENTED: function `render_board_image` has unannotated parameter(s): board, moves (core/game/othello/cog.py:38:0)

// UNIMPLEMENTED: function `board_attachment` has unannotated parameter(s): board, moves (core/game/othello/cog.py:74:0)

// UNIMPLEMENTED: return type of `new_board` cannot be determined uniquely from its return statements (core/game/othello/cog.py:79:0)

// UNIMPLEMENTED: function `captures` has unannotated parameter(s): board, player, row, col (core/game/othello/cog.py:85:0)

// UNIMPLEMENTED: function `legal_moves` has unannotated parameter(s): board, player (core/game/othello/cog.py:99:0)

// UNIMPLEMENTED: function `play_move` has unannotated parameter(s): board, player, row, col (core/game/othello/cog.py:103:0)

// UNIMPLEMENTED: function `record_result` has unannotated parameter(s): g (core/game/othello/cog.py:113:0)

// UNIMPLEMENTED: function `_copy_board` has unannotated parameter(s): board (core/game/othello/cog.py:140:0)

// UNIMPLEMENTED: function `_apply_move_copy` has unannotated parameter(s): board, player, move (core/game/othello/cog.py:144:0)

// UNIMPLEMENTED: function `_ai_score` has unannotated parameter(s): board, player (core/game/othello/cog.py:150:0)

// UNIMPLEMENTED: function `_ai_minimax` has unannotated parameter(s): board, turn, ai_color, depth, alpha, beta (core/game/othello/cog.py:160:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board, player, difficulty (core/game/othello/cog.py:181:0)

// UNIMPLEMENTED: function `render` has unannotated parameter(s): board (core/game/othello/cog.py:193:0)

pub struct OthelloGame {
    pub players: Value,
    pub board: Option<Value>,
    pub turn: Option<Value>,
    pub pass_count: i64,
    pub acted: bool,
    pub phase: String,
    pub mode: String,
    pub difficulty: Option<Value>,
}
impl OthelloGame {
    pub fn new(
        channel_id: Value,
        guild_id: Value,
        host_id: Value,
        mode: String,
        difficulty: i64,
    ) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            board: None,
            turn: None,
            pass_count: 0i64,
            acted: false,
            phase: String::new(),
            mode: String::new(),
            difficulty: None,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/othello/cog.py:201:8)
        __this.players = serde_json::json!({});
        __this.board = Some(serde_json::json!(new_board()));
        __this.turn = Some(serde_json::json!(BLACK));
        __this.pass_count = 0;
        __this.acted = false;
        __this.phase = "recruit".to_string();
        __this.mode = mode;
        __this.difficulty = Some(serde_json::json!(std::cmp::max(
            1,
            std::cmp::min(10, (difficulty as i64))
        )));
        __this
    }
    pub fn current_user(&mut self) -> Value {
        self.players
            .get(if self.turn == BLACK { BLACK } else { WHITE } as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone()
    }
    pub fn score(&mut self) -> (i64, i64) {
        (
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
                .into_iter()
                .sum::<i64>(),
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
                .into_iter()
                .sum::<i64>(),
        )
    }
}

pub fn board_panel(title: String, body: String, filename: String) -> GamePanelView {
    board_image_panel(title, body, filename)
}

// UNIMPLEMENTED: class OthelloMoveSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/othello/cog.py:223:0)

// UNIMPLEMENTED: class OthelloMovePanel: inheritance from GamePanelView is not supported in v1 (core/game/othello/cog.py:244:0)

// UNIMPLEMENTED: class Othello: inheritance from commands.Cog is not supported in v1 (core/game/othello/cog.py:262:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/othello/cog.py:470:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let (mut EMPTY, mut BLACK, mut WHITE) = (".", "●", "○");
        let mut DIRECTIONS =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        let mut ASSET_DIR = asset_path(vec!["reversi".to_string()]);
        let mut MOVE_LABELS = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>();
        let mut OthelloMoveView = OthelloMovePanel;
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
