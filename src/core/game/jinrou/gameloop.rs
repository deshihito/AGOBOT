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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/gameloop.py:7:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::KISHI;
pub use crate::core::support::emojis::MASAI;
pub use crate::core::support::emojis::MENHERA;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PANYA;
pub use crate::core::support::emojis::RESTART;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/gameloop.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/gameloop.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/gameloop.py:21:0)

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): _is_wolf_side (core/game/jinrou/gameloop.py:22:0)

pub use crate::core::game::jinrou::game::JinrouGame;

// UNIMPLEMENTED: project import `core.game.jinrou.helpers` has unresolved symbol(s): _check_and_reveal_ura_yakushoku, _get_display_role, _guide_role_lookup (core/game/jinrou/gameloop.py:24:0)

// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): NightActionView, RoleCheckView (core/game/jinrou/gameloop.py:25:0)

// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/jinrou/gameloop.py:26:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub struct GameLoopMixin {}
impl GameLoopMixin {
    // UNIMPLEMENTED: function `_start_game_loop` has unannotated parameter(s): channel (core/game/jinrou/gameloop.py:32:4)
    // UNIMPLEMENTED: function `run_discussion` has unannotated parameter(s): game, seconds, title (core/game/jinrou/gameloop.py:134:4)
    // UNIMPLEMENTED: function `run_night_phase` has unannotated parameter(s): game (core/game/jinrou/gameloop.py:172:4)
    // UNIMPLEMENTED: function `process_night_results` has unannotated parameter(s): game (core/game/jinrou/gameloop.py:235:4)
    // UNIMPLEMENTED: function `check_victory` has unannotated parameter(s): game (core/game/jinrou/gameloop.py:433:4)
}

pub const _BOUNDARY_LABELS: &[(&str, &str)] = &[
    ("roles_assigned", "役職を配った直後"),
    ("night_start", "夜の開始時点"),
    ("day_start", "夜が明けて昼に入る時点"),
    ("vote_done", "投票が確定した直後"),
];

// UNIMPLEMENTED: function `resume_game_loop` has unannotated parameter(s): cog, game, channel, boundary (core/game/jinrou/gameloop.py:472:0)

// UNIMPLEMENTED: function `restore_jinrou_sessions` has unannotated parameter(s): cog (core/game/jinrou/gameloop.py:527:0)

// UNIMPLEMENTED: function `_restore_jinrou_session` has unannotated parameter(s): cog, channel_id, entry (core/game/jinrou/gameloop.py:541:0)

fn main() {}
