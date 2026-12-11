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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/uno/cog.py:1:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): cached_display_name (core/game/uno/cog.py:2:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/game/uno/cog.py:4:0)

pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GAME_MSG_NOT_YOUR_TURN;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView (core/game/uno/cog.py:5:0)

// project import `core.game.uno` resolved via crate::

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/uno/cog.py:7:0)

// project import `core.game.hub` resolved via crate::

// import io (mapped)

// import random (mapped)

// import asyncio (mapped)

// import logging (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.uno")))
}

pub const SELECT_LIMIT: i64 = 25;

pub const TURN_TIMEOUT: f64 = 180.0;

pub const COLOR_TIMEOUT: f64 = 30.0;

pub const COLORS: &[&str] = &["赤", "青", "黄", "緑"];

// UNIMPLEMENTED: class UnoGame: field `channel_id` has no usable type annotation (from the __init__ parameter) (core/game/uno/cog.py:26:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/uno/cog.py:140:0)

// UNIMPLEMENTED: function `_host_ref` has unannotated parameter(s): host_id (core/game/uno/cog.py:169:0)

// UNIMPLEMENTED: class CardSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/uno/cog.py:174:0)

// UNIMPLEMENTED: class WildColorView: inheritance from GamePanelView is not supported in v1 (core/game/uno/cog.py:334:0)

// UNIMPLEMENTED: class GameControlView: inheritance from GamePanelView is not supported in v1 (core/game/uno/cog.py:415:0)

// UNIMPLEMENTED: class UnoDeclareView: inheritance from GamePanelView is not supported in v1 (core/game/uno/cog.py:493:0)

// UNIMPLEMENTED: class Uno: inheritance from commands.Cog is not supported in v1 (core/game/uno/cog.py:524:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/uno/cog.py:937:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("uno".to_string());
}
