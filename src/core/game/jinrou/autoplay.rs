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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/autoplay.py:7:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/autoplay.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/autoplay.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/autoplay.py:19:0)

pub use crate::core::game::jinrou::common::uranai_color;
// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): _is_wolf_side (core/game/jinrou/autoplay.py:20:0)

// project import `core.game.jinrou` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub struct AutoplayMixin {}
impl AutoplayMixin {
    fn __classvar_AUTOPLAY_NIGHT_ROLES() -> (String, String, String, String) {
        static DATA: std::sync::OnceLock<(String, String, String, String)> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            (
                "占い師".to_string(),
                "騎士".to_string(),
                "罠師".to_string(),
                "マサイ族".to_string(),
            )
        })
        .clone()
    }
    // UNIMPLEMENTED: function `_member_name` has unannotated parameter(s): game, p_id (core/game/jinrou/autoplay.py:30:4)
    // UNIMPLEMENTED: function `_autoplay_state` has unannotated parameter(s): game, p_id (core/game/jinrou/autoplay.py:40:4)
    // UNIMPLEMENTED: function `_autoplay_pick_target` has unannotated parameter(s): game, p_id, phase, legal_ids, instructions, describe_verb, fallback (core/game/jinrou/autoplay.py:46:4)
    // UNIMPLEMENTED: function `_autoplay_night` has unannotated parameter(s): game (core/game/jinrou/autoplay.py:62:4)
    // UNIMPLEMENTED: function `_notify_autoplay_night` has unannotated parameter(s): game, pid, role, t_id (core/game/jinrou/autoplay.py:103:4)
    // UNIMPLEMENTED: function `_autoplay_votes` has unannotated parameter(s): game (core/game/jinrou/autoplay.py:128:4)
}

fn main() {}
