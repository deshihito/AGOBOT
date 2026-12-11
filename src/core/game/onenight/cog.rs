//! ワンナイト人狼（3〜6人・約5分）。
//!
//! 夜フェーズ1回（役職アクション）→ 議論 → 投票 → 処刑で決着する
//! 本編人狼の短縮版。ロジックは core/game/onenight/onenight.py、勝者は party_ranking に
//! "onenight" として記録される。本編人狼（cogs/jinrou.py）とは別ゲーム。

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

// import asyncio (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/onenight/cog.py:11:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): fallback_name (core/game/onenight/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/onenight/cog.py:13:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GAME_MSG_NOT_JOINED;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, original_response_or_none, safe_delete (core/game/onenight/cog.py:16:0)

pub use crate::core::game::onenight::onenight::MAX_PLAYERS;
pub use crate::core::game::onenight::onenight::MIN_PLAYERS;
pub use crate::core::game::onenight::onenight::ROBBER;
pub use crate::core::game::onenight::onenight::SEER;
pub use crate::core::game::onenight::onenight::VILLAGER;
pub use crate::core::game::onenight::onenight::WOLF;
// UNIMPLEMENTED: project import `core.game.onenight.onenight` has unresolved symbol(s): ROLE_INFO, OneNightSession (core/game/onenight/cog.py:17:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.onenight.cog"))
}

pub const GAME_ID: &str = "onenight";

pub const RECRUIT_SECONDS: i64 = 60;

pub const NIGHT_SECONDS: i64 = 90;

pub const DISCUSS_SECONDS: i64 = 120;

pub const VOTE_SECONDS: i64 = 60;

// UNIMPLEMENTED: class Runtime: field `acted` has no usable type annotation (from the __init__ parameter) (core/game/onenight/cog.py:31:0)

// UNIMPLEMENTED: function `_name` has unannotated parameter(s): bot, guild, user_id (core/game/onenight/cog.py:38:0)

// UNIMPLEMENTED: class SeerSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/onenight/cog.py:44:0)

// UNIMPLEMENTED: class RobberSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/onenight/cog.py:68:0)

// UNIMPLEMENTED: class NightPanel: inheritance from GamePanelView is not supported in v1 (core/game/onenight/cog.py:89:0)

// UNIMPLEMENTED: class SkipPanel: inheritance from GamePanelView is not supported in v1 (core/game/onenight/cog.py:128:0)

// UNIMPLEMENTED: class VotePanel: inheritance from GamePanelView is not supported in v1 (core/game/onenight/cog.py:148:0)

// UNIMPLEMENTED: class VoteSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/onenight/cog.py:158:0)

// UNIMPLEMENTED: class OneNight: inheritance from commands.Cog is not supported in v1 (core/game/onenight/cog.py:172:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/onenight/cog.py:265:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("onenight".to_string());
    let mut NightView = NightPanel;
    let mut SkipView = SkipPanel;
}
