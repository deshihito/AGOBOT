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

// import io (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/doubt/cog.py:5:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): fallback_name (core/game/doubt/cog.py:6:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::board_image::render_card_pile;
// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card, render_card_hand (core/game/doubt/cog.py:8:0)

pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GAME_MSG_NOT_JOINED;
pub use crate::core::game::hub::game_v2::GAME_MSG_NOT_YOUR_TURN;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/doubt/cog.py:9:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/doubt/cog.py:10:0)

// project import `core.general` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.doubt")))
}

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/game/doubt/cog.py:23:0)

pub const SUIT_ORDER: &[(&str, i64)] = &[("S", 0), ("H", 1), ("D", 2), ("C", 3), ("JK", 4)];

pub const SELECT_LIMIT: i64 = 25;

// UNIMPLEMENTED: return type of `card_sort_key` cannot be determined uniquely from its return statements (core/game/doubt/cog.py:29:0)

// UNIMPLEMENTED: function `sort_hand` has unannotated parameter(s): hand (core/game/doubt/cog.py:41:0)

pub const _RANK_LABELS: &[(i64, &str)] = &[(1, "A"), (11, "J"), (12, "Q"), (13, "K")];

// UNIMPLEMENTED: return type of `card_spec_of` cannot be determined uniquely from its return statements (core/game/doubt/cog.py:50:0)

// UNIMPLEMENTED: function `hand_file` has unannotated parameter(s): hand, filename (core/game/doubt/cog.py:59:0)

// UNIMPLEMENTED: function `field_file` has unannotated parameter(s): filename (core/game/doubt/cog.py:66:0)

// UNIMPLEMENTED: class DoubtEngine: field `players` has no usable type annotation (from the __init__ parameter) (core/game/doubt/cog.py:76:0)

// UNIMPLEMENTED: class CardSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/doubt/cog.py:110:0)

// UNIMPLEMENTED: class CardSelectView: inheritance from discord.ui.View is not supported in v1 (core/game/doubt/cog.py:160:0)

// UNIMPLEMENTED: class GameControlView: inheritance from GamePanelView is not supported in v1 (core/game/doubt/cog.py:168:0)

// UNIMPLEMENTED: class DoubtJoinView: inheritance from LobbyView is not supported in v1 (core/game/doubt/cog.py:235:0)

// UNIMPLEMENTED: class Doubt: inheritance from commands.Cog is not supported in v1 (core/game/doubt/cog.py:268:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/doubt/cog.py:447:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("doubt".to_string());
}
