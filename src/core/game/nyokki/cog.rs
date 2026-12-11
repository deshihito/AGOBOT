//! にょっきゲーム（元ネタ: たけのこニョッキ）。
//!
//! 宣言はボタンではなく、対戦を開始したチャンネルでの実際の発言で行う。
//! 「数字＋ニョッキ」の全文一致（core/game/nyokki/nyokki.py の
//! ``parse_declaration``）を宣言として拾い、最初の宣言へのリアクションと
//! 状態パネルの編集で進行を表示する。CPU の宣言は Bot がそのチャンネルに
//! 実際に発言する形にする。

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

// import random (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/nyokki/cog.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/nyokki/cog.py:16:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, original_response_or_none, safe_delete (core/game/nyokki/cog.py:19:0)

pub use crate::core::game::nyokki::nyokki::MAX_PLAYERS;
pub use crate::core::game::nyokki::nyokki::MAX_ROUNDS;
pub use crate::core::game::nyokki::nyokki::MIN_PLAYERS;
pub use crate::core::game::nyokki::nyokki::WINDOW_SECONDS;
// UNIMPLEMENTED: project import `core.game.nyokki.nyokki` has unresolved symbol(s): NyokkiSession, parse_declaration (core/game/nyokki/cog.py:26:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.nyokki.cog"))
}

pub const GAME_ID: &str = "nyokki";

pub const RECRUIT_SECONDS: i64 = 60;

pub const POLL_SECONDS: f64 = 0.25;

pub const ROUND_NOTICE_SECONDS: i64 = 4;

pub fn __data_CPU_ID_BASE() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| -1000)
}

pub const CHANT: &str = "たけのこ、たけのこ、ニョッキッキ！";

pub const REACTION_FIRST: &str = "🌱";

pub const REACTION_COLLISION: &str = "💥";

pub const REACTION_WRONG: &str = "❌";

// UNIMPLEMENTED: class _Match: field `channel` has no usable type annotation (from the __init__ parameter) (core/game/nyokki/cog.py:50:0)

// UNIMPLEMENTED: class Nyokki: inheritance from commands.Cog is not supported in v1 (core/game/nyokki/cog.py:64:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/nyokki/cog.py:364:0)

fn main() {}
