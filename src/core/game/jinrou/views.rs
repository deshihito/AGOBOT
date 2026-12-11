use serde_json::Value;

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/views.py:7:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::AGOMUNIMUNI;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::LOADING;
pub use crate::core::support::emojis::MASAI;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::REIBAI;
pub use crate::core::support::emojis::SUCCESS;
pub use crate::core::support::emojis::URANAI;

// project import `core.game.jinrou` resolved via crate::

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/views.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/jinrou/views.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.jinrou` resolved via crate::

// project import `core.game.hub` resolved via crate::

// import math (mapped)

// project import `config` resolved via crate::

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): * (core/game/jinrou/views.py:19:0)

pub use crate::core::game::jinrou::common::reibai_color;
pub use crate::core::game::jinrou::common::uranai_color;

pub use crate::core::game::jinrou::game::JinrouGame;

// UNIMPLEMENTED: project import `core.game.jinrou.helpers` has unresolved symbol(s): _get_display_role (core/game/jinrou/views.py:22:0)

pub use crate::core::game::hub::game_v2::lobby_msg_full;
pub use crate::core::game::hub::game_v2::lobby_msg_not_enough;
pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::LOBBY_MSG_ALREADY_JOINED;
pub use crate::core::game::hub::game_v2::LOBBY_MSG_ALREADY_STARTED;
pub use crate::core::game::hub::game_v2::LOBBY_MSG_HOST_CANNOT_LEAVE;
pub use crate::core::game::hub::game_v2::LOBBY_MSG_NOT_HOST;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, refresh_panel (core/game/jinrou/views.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub const MIN_PLAYERS: i64 = 5;

// UNIMPLEMENTED: function `_ephemeral_text` has unannotated parameter(s): interaction (core/game/jinrou/views.py:41:0)

// UNIMPLEMENTED: function `_complete_setup` has unannotated parameter(s): interaction, game, cog, channel (core/game/jinrou/views.py:46:0)

// UNIMPLEMENTED: class SetupView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:57:0)

// UNIMPLEMENTED: class AdvancedSetupView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:172:0)

// UNIMPLEMENTED: class RecruitView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:223:0)

// UNIMPLEMENTED: class ReplayView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:361:0)

pub struct GlobalChannelProxy {
    pub game: Option<Value>,
}
impl GlobalChannelProxy {
    pub fn new(game: Value) -> Self {
        let mut __this = Self { game: None };
        __this.game = Some(game);
        __this
    }
    pub fn __getattr__<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `__getattr__` has unannotated parameter `name`")
    }
    // UNIMPLEMENTED: return type of `send` cannot be determined uniquely from its return statements (core/game/jinrou/views.py:408:4)
}

// UNIMPLEMENTED: class GlobalJoinView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:427:0)

// UNIMPLEMENTED: class RoleCheckView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:468:0)

// UNIMPLEMENTED: class NightActionView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:581:0)

// UNIMPLEMENTED: class ActionSelectView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:647:0)

// UNIMPLEMENTED: class PublicVoteView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:720:0)

// UNIMPLEMENTED: class ChairmanVoteView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:745:0)

fn main() {}
