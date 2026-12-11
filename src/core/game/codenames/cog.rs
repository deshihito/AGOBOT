//! コードネーム型チーム連想ゲーム（各チーム2人以上）。
//!
//! リーダーはモーダルからヒント（単語＋個数）を出し、味方はセレクトで
//! 単語を選ぶ。キーカードはリーダーの ephemeral 表示でのみ見られる。
//! 進行は core/game/codenames/codenames.py の状態機械に従う。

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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import random (mapped)

pub use crate::core::support::emojis::FAILED;

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/codenames/cog.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/codenames/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): codenames_key_cells, codenames_public_cells, render_cached, render_codenames_board (core/game/codenames/cog.py:19:0)

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, refresh_panel (core/game/codenames/cog.py:21:0)

pub use crate::core::game::codenames::codenames::other_team;
pub use crate::core::game::codenames::codenames::CodenamesGame;
pub use crate::core::game::codenames::codenames::TEAM_LABEL;

pub const GAME_ID: &str = "codenames";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 45;

pub const KIND_MARK: &[(&str, &str)] = &[
    ("red", "🔴"),
    ("blue", "🔵"),
    ("neutral", "⚪"),
    ("assassin", "💀"),
];

// UNIMPLEMENTED: function `status_text` has unannotated parameter(s): session (core/game/codenames/cog.py:34:0)

pub fn board_png(game: CodenamesGame, key_view: bool) -> Vec<u8> {
    if key_view {
        let mut cells = codenames_key_cells(game.key, game.revealed);
    } else {
        let mut cells = codenames_public_cells(game.key, game.revealed);
    }
    let mut key = (
        "codenames-board",
        game.words.into_iter().collect::<Vec<_>>(),
        cells.into_iter().collect::<Vec<_>>(),
        key_view,
    );
    render_cached(key, || render_codenames_board(game.words, cells))
}

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (core/game/codenames/cog.py:67:0)

// UNIMPLEMENTED: class HintModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/codenames/cog.py:72:0)

// UNIMPLEMENTED: class ControlPanel: inheritance from GamePanelView is not supported in v1 (core/game/codenames/cog.py:94:0)

// UNIMPLEMENTED: class GuessSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/codenames/cog.py:154:0)

// UNIMPLEMENTED: class TeamJoinPanel: inheritance from GamePanelView is not supported in v1 (core/game/codenames/cog.py:186:0)

// UNIMPLEMENTED: class Codenames: inheritance from commands.Cog is not supported in v1 (core/game/codenames/cog.py:234:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/codenames/cog.py:288:0)

pub fn main() {
    let mut logger = __XlateLogger::new("core.game.codenames.cog");
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut ControlView = ControlPanel;
    let mut TeamJoinView = TeamJoinPanel;
}
