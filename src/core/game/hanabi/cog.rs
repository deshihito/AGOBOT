//! 「花火大会」（Hanabi 系の協力カードゲーム）。
//!
//! 盤面表現: 場の山・他人の手札はタイル状の視覚情報なので、PIL タイル画像
//! （core/board_image.render_tiles）で共有パネルに表示し、手番ごとに
//! edit_message_v2（添付再送つき）で差し替える。自分の手札の実物は誰にも
//! （本人にも）出さず、「盤面を見る」ephemeral では他人手札＋自分の
//! ヒント情報だけを V2 テキストで本人に表示する。操作はボタン＋セレクト。

use std::collections::HashMap;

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hanabi/cog.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/hanabi/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::board_image::render_tiles;

pub use crate::core::game::hub::game_guides::preview_notice_line;
pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/hanabi/cog.py:19:0)

pub use crate::core::game::hanabi::hanabi::HanabiGame;
pub use crate::core::game::hanabi::hanabi::COLORS;
pub use crate::core::game::hanabi::hanabi::COLOR_EMOJI;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/game/hanabi/cog.py:21:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hanabi.cog"))
}

pub const GAME_ID: &str = "hanabi";

pub const RECRUIT_SECONDS: i64 = 60;

pub const TURN_SECONDS: i64 = 180;

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 5;

pub const TILE_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("赤", (229, 115, 115)),
    ("青", (100, 181, 246)),
    ("黄", (255, 213, 79)),
    ("緑", (129, 199, 132)),
    ("白", (236, 239, 241)),
];

pub fn board_png(game: HanabiGame, names: HashMap<i64, String>) -> Vec<u8> {
    let mut rows = vec![(COLORS)
        .iter()
        .cloned()
        .map(|c| {
            (
                if (game
                    .piles
                    .get(c)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c)))
                    .clone()
                    != 0)
                {
                    format!(
                        "{}",
                        game.piles
                            .get(c)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c)))
                            .clone()
                    )
                } else {
                    "―"
                },
                TILE_COLORS
                    .iter()
                    .find(|(__k, _)| *__k == c)
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c))),
            )
        })
        .collect::<Vec<_>>()];
    for uid in game.players {
        rows.push(
            game.hands
                .get(&uid)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                .clone()
                .iter()
                .filter_map(|__comp_item| {
                    let (color, num) = __comp_item.clone();
                    Some((
                        format!("{}", num),
                        TILE_COLORS
                            .iter()
                            .find(|(__k, _)| *__k == color)
                            .map(|(_, __v)| *__v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", color))),
                    ))
                })
                .collect::<Vec<_>>(),
        );
    }
    render_tiles(rows, 52, "花火の場（1行目=完成状況）")
}

pub fn board_text(game: HanabiGame) -> String {
    let mut piles = (COLORS)
        .iter()
        .cloned()
        .map(|c| {
            format!(
                "{}{}",
                COLOR_EMOJI
                    .iter()
                    .find(|(__k, _)| *__k == c)
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c))),
                {
                    let __v = (game
                        .piles
                        .get(c)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c)))
                        .clone())
                    .clone();
                    if (__v != 0) {
                        __v
                    } else {
                        "―"
                    }
                }
            )
        })
        .join(" ");
    let mut discards = {
        let __v = (game
            .discards
            .iter()
            .cloned()
            .filter_map(|__comp_item| {
                let (c, n) = __comp_item.clone();
                Some(format!(
                    "{}{}",
                    COLOR_EMOJI
                        .iter()
                        .find(|(__k, _)| *__k == c)
                        .map(|(_, __v)| *__v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", c))),
                    n
                ))
            })
            .join(" "))
        .clone();
        if !__v.is_empty() {
            __v
        } else {
            "なし"
        }
    };
    format!("場: {}（スコア {}/25）\nヒント ⭐×{}／導火線 💥残り{}／山札 {}枚\n捨て札: {}\n手番: <@{}> ／ 手札の並びは画像の2行目以降が参加順です", piles, game.score, game.hints, game.fuse, ((game.deck).len() as i64), discards, game.current)
}

// UNIMPLEMENTED: class ActionSelectView: inheritance from discord.ui.View is not supported in v1 (core/game/hanabi/cog.py:51:0)

// UNIMPLEMENTED: class HintView: inheritance from discord.ui.View is not supported in v1 (core/game/hanabi/cog.py:76:0)

// UNIMPLEMENTED: class Hanabi: inheritance from commands.Cog is not supported in v1 (core/game/hanabi/cog.py:116:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/hanabi/cog.py:306:0)

fn main() {}
