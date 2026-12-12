//! 「星か爆弾か」（Skull 系ブラフ＆競りゲーム）。
//!
//! 盤面表現: 各人の山はディスク画像で示す（2026-11-08 の残存ギャップ対応で
//! テキストから画像化）。画像に渡すのは伏せディスクの「枚数」と公開済みの
//! めくれ結果だけ で、中身は最後まで共有面に出ない（秘匿の構造担保）。
//! 操作フェーズごとにパネルを差し替える（配置/競り/めくり）。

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hoshi/cog.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/hoshi/cog.py:14:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_hoshi_board (core/game/hoshi/cog.py:17:0)

pub use crate::core::game::hub::game_guides::preview_notice_line;
pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/hoshi/cog.py:18:0)

pub use crate::core::game::hoshi::hoshi::HoshiGame;
pub use crate::core::game::hoshi::hoshi::BOMB;
pub use crate::core::game::hoshi::hoshi::FLOWER;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hoshi.cog"))
}

pub const GAME_ID: &str = "hoshi";

pub const RECRUIT_SECONDS: i64 = 60;

pub const PHASE_SECONDS: i64 = 120;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 6;

pub fn status_text(game: HoshiGame) -> String {
    let mut lines: Vec<String> = Vec::new();
    for uid in game.players {
        let mut mark = if game.eliminated.contains(&uid) {
            "💀脱落"
        } else {
            format!(
                "成功{}/2・残り{}枚",
                game.wins
                    .get(&uid)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                    .clone(),
                game.owned
                    .get(&uid)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                    .clone()
                    .values()
                    .cloned()
                    .collect::<Vec<_>>()
                    .iter()
                    .cloned()
                    .sum::<i64>()
                    + ((game
                        .stacks
                        .get(&uid)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                        .clone())
                    .len() as i64)
            )
        };
        lines.push(format!(
            "<@{}>: 伏せ{}枚（{}）",
            uid,
            ((game
                .stacks
                .get(&uid)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                .clone())
            .len() as i64),
            mark
        ));
    }
    lines.join("\n")
}

pub fn board_rows(game: HoshiGame) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    for (i, uid) in game
        .players
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut label = format!("プレイヤー{}", i + 1);
        if game.eliminated.contains(&uid) {
            label.push_str("（脱落）");
        } else {
            label.push_str(&format!(
                "（成功{}/2）",
                game.wins
                    .get(&uid)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                    .clone()
            ));
        }
        rows.push(serde_json::Value::Object(
            vec![
                (
                    ("label").to_string(),
                    serde_json::to_value(&(label)).unwrap(),
                ),
                (
                    ("stack").to_string(),
                    serde_json::to_value(
                        &((game
                            .stacks
                            .get(&uid)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                            .clone())
                        .len() as i64),
                    )
                    .unwrap(),
                ),
                (
                    ("flipped").to_string(),
                    serde_json::to_value(
                        &(game
                            .flipped
                            .iter()
                            .filter_map(|__comp_item| {
                                let (owner, kind) = __comp_item.clone();
                                if owner == uid {
                                    Some(kind)
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("active").to_string(),
                    serde_json::to_value(
                        &(game.phase.as_str() != "done" && getattr(game, "current", ()) == uid),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    rows
}

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (core/game/hoshi/cog.py:58:0)

// UNIMPLEMENTED: class Hoshi: inheritance from commands.Cog is not supported in v1 (core/game/hoshi/cog.py:66:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/hoshi/cog.py:282:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register("hoshi".to_string());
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
