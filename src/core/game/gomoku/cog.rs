//! /game の五目並べ（2人対戦 / CPU、15×15）。
//!
//! 盤面は PIL で描く PNG、移動はX（横）→Y（縦）のセレクト（座標表記は
//! X/Y 統一、レビュー対応 2026-11-06）。対人戦は
//! core/game/hub/party_ranking.py の勝数と core/game/hub/elo.py のレートに記録し、
//! 対局は core/game/hub/game_restore.py で再起動復旧する（オセロと同じ型）。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH (core/game/gomoku/cog.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/gomoku/cog.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/gomoku/cog.py:16:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/gomoku/cog.py:17:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::GAME_MSG_ONLY_CURRENT_PLAYER;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, board_image_panel (core/game/gomoku/cog.py:21:0)

pub use crate::core::game::gomoku::gomoku::SIZE;
// UNIMPLEMENTED: project import `core.game.gomoku.gomoku` has unresolved symbol(s): BLACK, EMPTY, WHITE, choose_ai_move, is_full, is_win_at, legal_moves, new_board, winner (core/game/gomoku/cog.py:22:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.gomoku.cog"))
}

pub const GAME_ID: &str = "gomoku";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 60;

pub const IMG_SIZE: i64 = 640;

pub const MARGIN: i64 = 40;

pub fn __global__BASE_CACHE() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: return type of `_wood_base` cannot be determined uniquely from its return statements (core/game/gomoku/cog.py:39:0)

// UNIMPLEMENTED: function `render_board_image` has unannotated parameter(s): board, last (core/game/gomoku/cog.py:66:0)

// UNIMPLEMENTED: function `board_attachment` has unannotated parameter(s): board, last (core/game/gomoku/cog.py:116:0)

// UNIMPLEMENTED: function `record_result` has unannotated parameter(s): g (core/game/gomoku/cog.py:121:0)

pub struct GomokuGame {
    pub players: Value,
    pub board: Option<Value>,
    pub turn: Option<Value>,
    pub acted: bool,
    pub phase: String,
    pub mode: String,
    pub difficulty: Option<Value>,
    pub last_move: Option<Value>,
}
impl GomokuGame {
    pub fn new(
        channel_id: Value,
        guild_id: Value,
        host_id: Value,
        mode: String,
        difficulty: i64,
    ) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            board: None,
            turn: None,
            acted: false,
            phase: String::new(),
            mode: String::new(),
            difficulty: None,
            last_move: None,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/gomoku/cog.py:141:8)
        __this.players = serde_json::json!({});
        __this.board = Some(serde_json::json!(new_board()));
        __this.turn = Some(serde_json::json!(BLACK));
        __this.acted = false;
        __this.phase = "recruit".to_string();
        __this.mode = mode;
        __this.difficulty = Some(serde_json::json!(std::cmp::max(
            1,
            std::cmp::min(10, (difficulty as i64))
        )));
        __this.last_move = None;
        __this
    }
    pub fn current_user(&mut self) -> &Value {
        __get(&self.players, self.turn)
    }
}

// UNIMPLEMENTED: class MovePanel: inheritance from GamePanelView is not supported in v1 (core/game/gomoku/cog.py:155:0)

pub fn board_panel(title: String, body: String) -> GamePanelView {
    board_image_panel(title, body, "gomoku_board.png")
}

// UNIMPLEMENTED: class Gomoku: inheritance from commands.Cog is not supported in v1 (core/game/gomoku/cog.py:219:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/gomoku/cog.py:408:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut MoveView = MovePanel;
}
