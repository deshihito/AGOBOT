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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/lifecycle.py:7:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/jinrou/lifecycle.py:10:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/lifecycle.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/lifecycle.py:14:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/lifecycle.py:21:0)

pub use crate::core::game::jinrou::common::AHO_FAKE_CANDIDATES;

pub use crate::core::game::jinrou::game::JinrouGame;

// UNIMPLEMENTED: project import `core.game.jinrou.ratings` has unresolved symbol(s): can_end_game, surrender_winner_is_wolf (core/game/jinrou/lifecycle.py:24:0)

pub use crate::core::game::jinrou::views::GlobalChannelProxy;
// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): GlobalJoinView, SetupView (core/game/jinrou/lifecycle.py:25:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub struct LifecycleMixin {}
impl LifecycleMixin {
    // UNIMPLEMENTED: function `get_game` has unannotated parameter(s): channel_id (core/game/jinrou/lifecycle.py:31:4)
    // UNIMPLEMENTED: function `get_wolves_names` has unannotated parameter(s): game (core/game/jinrou/lifecycle.py:37:4)
    // UNIMPLEMENTED: decorator `@commands.Cog.listener()` is unsupported by default (core/game/jinrou/lifecycle.py:51:4)
    // UNIMPLEMENTED: function `on_message` has unannotated parameter(s): message (core/game/jinrou/lifecycle.py:51:4)
    // UNIMPLEMENTED: function `assign_roles` has unannotated parameter(s): game (core/game/jinrou/lifecycle.py:155:4)
    // UNIMPLEMENTED: function `_check_mokumoku_reveal` has unannotated parameter(s): game, dead_id (core/game/jinrou/lifecycle.py:274:4)
    // UNIMPLEMENTED: function `force_end` has unannotated parameter(s): interaction (core/game/jinrou/lifecycle.py:294:4)
    // UNIMPLEMENTED: function `start_recruit` has unannotated parameter(s): interaction (core/game/jinrou/lifecycle.py:351:4)
    // UNIMPLEMENTED: function `open_setup` has unannotated parameter(s): interaction (core/game/jinrou/lifecycle.py:356:4)
}

fn main() {}
