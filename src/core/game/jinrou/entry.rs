use std::collections::HashMap;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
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

// import logging (mapped)

// typing import (Optional) (erased)

// import asyncio (mapped)

// import random (mapped)

// import collections (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/entry.py:7:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): fallback_name, resolve_display_names (core/game/jinrou/entry.py:9:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/entry.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/entry.py:13:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

pub use crate::core::game::jinrou::autoplay::AutoplayMixin;
// UNIMPLEMENTED: project import `core.game.jinrou.autoplay` has unresolved symbol(s): logger (core/game/jinrou/entry.py:19:0)

pub use crate::core::game::jinrou::common::reibai_color;
pub use crate::core::game::jinrou::common::uranai_color;
pub use crate::core::game::jinrou::common::AHO_FAKE_CANDIDATES;
pub use crate::core::game::jinrou::common::ELO_BASE_K;
pub use crate::core::game::jinrou::common::ELO_STARTING_RATING;
pub use crate::core::game::jinrou::common::ELO_WOLF_WIN_K;
pub use crate::core::game::jinrou::common::HELP_ROLES;
pub use crate::core::game::jinrou::common::RATINGS_TABLE;
// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): logger, db_api, BLACK_ROLES_URANAI, BLACK_ROLES_REIBAI, URA_YAKUSHOKU, _is_wolf_side (core/game/jinrou/entry.py:20:0)

pub use crate::core::game::jinrou::game::JinrouGame;
// UNIMPLEMENTED: project import `core.game.jinrou.game` has unresolved symbol(s): logger (core/game/jinrou/entry.py:21:0)

pub use crate::core::game::jinrou::gameloop::GameLoopMixin;
// UNIMPLEMENTED: project import `core.game.jinrou.gameloop` has unresolved symbol(s): logger, restore_jinrou_sessions (core/game/jinrou/entry.py:22:0)

// UNIMPLEMENTED: project import `core.game.jinrou.helpers` has unresolved symbol(s): logger, _guide_role_lookup, _get_display_role, _check_and_reveal_ura_yakushoku (core/game/jinrou/entry.py:23:0)

pub use crate::core::game::jinrou::lifecycle::LifecycleMixin;
// UNIMPLEMENTED: project import `core.game.jinrou.lifecycle` has unresolved symbol(s): logger (core/game/jinrou/entry.py:24:0)

// UNIMPLEMENTED: project import `core.game.jinrou.ratings` has unresolved symbol(s): logger, calculate_elo_change, can_end_game (core/game/jinrou/entry.py:25:0)

pub use crate::core::game::jinrou::results::ResultsMixin;
// UNIMPLEMENTED: project import `core.game.jinrou.results` has unresolved symbol(s): logger (core/game/jinrou/entry.py:26:0)

pub use crate::core::game::jinrou::views::GlobalChannelProxy;
// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): logger, SetupView, AdvancedSetupView, RecruitView, ReplayView, GlobalJoinView, RoleCheckView, NightActionView, ActionSelectView, PublicVoteView, ChairmanVoteView (core/game/jinrou/entry.py:27:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/jinrou/entry.py:28:0)

pub const JINROU_ACCENT: (i64, i64, i64) = (185, 28, 28);

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub async fn get_player_rating(player_id: i64) -> f64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<f64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<f64> {
                let mut response = db_api
                    .table(RATINGS_TABLE)
                    .select("rating")
                    .eq("player_id", player_id)
                    .execute();
                if response.data && ((response.data).len() as i64) > 0 {
                    return Some((todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type") as f64));
                } else {
                    return Some(ELO_STARTING_RATING);
                }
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<f64> {
                                let e: String = __exc.msg.clone();
                                __data_logger()
                                    .exception(&format!("{}", "人狼のレート取得に失敗しました"));
                                return Some(ELO_STARTING_RATING);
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
    unreachable!();
}

pub async fn update_player_rating(player_id: i64, new_rating: f64, won: Option<bool>) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<()> {
                let mut response = db_api
                    .table(RATINGS_TABLE)
                    .select("id, wins, losses, games_played")
                    .eq("player_id", player_id)
                    .execute();
                let mut row = if response.data {
                    todo!("UNIMPLEMENTED: untyped subscript inside `try`/`except` cannot guarantee KeyError/IndexError exception type")
                } else {
                    ()
                };
                let mut values = HashMap::from([("rating".to_string(), new_rating)]);
                if won.is_some() {
                    values["wins"] = serde_json::json!(
                        (row || __truthy(&serde_json::json!({})).get("wins") || (0 != 0) as i64)
                            + (if (won).is_some() { 1 } else { 0 })
                    );
                    values["losses"] = serde_json::json!(
                        (row || __truthy(&serde_json::json!({})).get("losses") || (0 != 0) as i64)
                            + (if (won).is_some() { 0 } else { 1 })
                    );
                    values["games_played"] = serde_json::json!(
                        (row || __truthy(&serde_json::json!({})).get("games_played")
                            || (0 != 0) as i64)
                            + 1
                    );
                }
                if row {
                    values["updated_at"] = serde_json::json!("now()");
                    db_api
                        .table(RATINGS_TABLE)
                        .update(values)
                        .eq("player_id", player_id)
                        .execute();
                } else {
                    db_api
                        .table(RATINGS_TABLE)
                        .insert(todo!(
                            "UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust"
                        ))
                        .execute();
                }
                None
            },
        ));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                let e: String = __exc.msg.clone();
                                __data_logger()
                                    .exception(&format!("{}", "人狼のレート更新に失敗しました"));
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return;
        }
    }
}

// UNIMPLEMENTED: return type of `get_top_ratings` cannot be determined uniquely from its return statements (core/game/jinrou/entry.py:69:0)

// UNIMPLEMENTED: class JinrouCog: inheritance from LifecycleMixin, GameLoopMixin, AutoplayMixin, ResultsMixin, commands.Cog is not supported in v1 (core/game/jinrou/entry.py:79:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/jinrou/entry.py:180:0)

fn main() {}
