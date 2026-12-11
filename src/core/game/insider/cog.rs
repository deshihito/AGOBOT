//! 「潜入者」（Insider 系の正体隠匿・質問推理ゲーム）。
//!
//! 盤面表現: 盤面を持たない会話ゲームのため V2 構造化テキストのみ（画像化対象外。
//! 判断は実装ログ参照）。質問は自由チャット、マスターの回答はボタン、
//! お題当てはモーダル、投票はセレクトで行う。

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/insider/cog.py:11:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/insider/cog.py:12:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/insider/cog.py:15:0)

pub use crate::core::game::insider::insider::QUESTION_LIMIT;
// UNIMPLEMENTED: project import `core.game.insider.insider` has unresolved symbol(s): InsiderGame (core/game/insider/cog.py:16:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.insider.cog"))
}

pub const GAME_ID: &str = "insider";

pub const RECRUIT_SECONDS: i64 = 60;

pub const VOTE_SECONDS: i64 = 60;

pub const MIN_PLAYERS: i64 = 4;

pub const MAX_PLAYERS: i64 = 8;

// UNIMPLEMENTED: class GuessModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/insider/cog.py:29:0)

// UNIMPLEMENTED: class Insider: inheritance from commands.Cog is not supported in v1 (core/game/insider/cog.py:41:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/insider/cog.py:224:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("insider".to_string());
}
