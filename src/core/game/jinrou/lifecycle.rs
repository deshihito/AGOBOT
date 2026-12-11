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

// UNIMPLEMENTED: project import `core.game.jinrou.game` has unresolved symbol(s): JinrouGame (core/game/jinrou/lifecycle.py:23:0)

// UNIMPLEMENTED: project import `core.game.jinrou.ratings` has unresolved symbol(s): can_end_game, surrender_winner_is_wolf (core/game/jinrou/lifecycle.py:24:0)

// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): GlobalChannelProxy, GlobalJoinView, SetupView (core/game/jinrou/lifecycle.py:25:0)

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
