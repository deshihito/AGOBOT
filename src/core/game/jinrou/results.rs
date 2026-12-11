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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/results.py:7:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::HAGE;
pub use crate::core::support::emojis::REIBAI;
pub use crate::core::support::emojis::SUCCESS;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/results.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/results.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/results.py:20:0)

pub use crate::core::game::jinrou::common::reibai_color;
// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): _is_wolf_side (core/game/jinrou/results.py:21:0)

// UNIMPLEMENTED: project import `core.game.jinrou.helpers` has unresolved symbol(s): _check_and_reveal_ura_yakushoku, _guide_role_lookup (core/game/jinrou/results.py:22:0)

// UNIMPLEMENTED: project import `core.game.jinrou.views` has unresolved symbol(s): ChairmanVoteView, PublicVoteView, ReplayView (core/game/jinrou/results.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub struct ResultsMixin {}
impl ResultsMixin {
    // UNIMPLEMENTED: function `_send_exile_summary` has unannotated parameter(s): game, lines (core/game/jinrou/results.py:29:4)
    // UNIMPLEMENTED: function `_record_wins` has unannotated parameter(s): game, user_ids (core/game/jinrou/results.py:34:4)
    // UNIMPLEMENTED: function `_record_team_win` has unannotated parameter(s): game (core/game/jinrou/results.py:44:4)
    // UNIMPLEMENTED: function `_check_koumorimuni_win` has unannotated parameter(s): game (core/game/jinrou/results.py:64:4)
    // UNIMPLEMENTED: function `_announce_final_roles` has unannotated parameter(s): game (core/game/jinrou/results.py:76:4)
    // UNIMPLEMENTED: function `_notify_reibai` has unannotated parameter(s): game, executed_id (core/game/jinrou/results.py:95:4)
    // UNIMPLEMENTED: function `apply_forced_execution` has unannotated parameter(s): game, target_id (core/game/jinrou/results.py:134:4)
    // UNIMPLEMENTED: function `_execute_player` has unannotated parameter(s): game, target_id (core/game/jinrou/results.py:141:4)
    // UNIMPLEMENTED: function `run_voting_phase` has unannotated parameter(s): game (core/game/jinrou/results.py:196:4)
    // UNIMPLEMENTED: function `run_chairman_vote_phase` has unannotated parameter(s): game (core/game/jinrou/results.py:255:4)
}

fn main() {}
