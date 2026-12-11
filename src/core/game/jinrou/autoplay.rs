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
