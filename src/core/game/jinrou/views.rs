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

// UNIMPLEMENTED: project import `core.game.jinrou.game` has unresolved symbol(s): JinrouGame (core/game/jinrou/views.py:21:0)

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

// UNIMPLEMENTED: class GlobalChannelProxy: field `game` has no usable type annotation (from the __init__ parameter) (core/game/jinrou/views.py:401:0)

// UNIMPLEMENTED: class GlobalJoinView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:427:0)

// UNIMPLEMENTED: class RoleCheckView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:468:0)

// UNIMPLEMENTED: class NightActionView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:581:0)

// UNIMPLEMENTED: class ActionSelectView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:647:0)

// UNIMPLEMENTED: class PublicVoteView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:720:0)

// UNIMPLEMENTED: class ChairmanVoteView: inheritance from GamePanelView is not supported in v1 (core/game/jinrou/views.py:745:0)

fn main() {}
