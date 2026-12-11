//! /game の将棋（2人対戦、セレクト・座標入力、手駒・二歩対応）。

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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/shogi/cog.py:6:0)

// import pathlib (mapped)

pub use crate::core::paths::asset_path;
// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH, REPO_ROOT (core/game/shogi/cog.py:8:0)

pub use crate::core::support::emojis::LEFT;
pub use crate::core::support::emojis::RIGHT;

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): schedule_message_delete (core/game/shogi/cog.py:10:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/shogi/cog.py:12:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/shogi/cog.py:13:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::_page_starts;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, board_image_panel, safe_delete, paginate_labels (core/game/shogi/cog.py:16:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/shogi/cog.py:17:0)

pub use crate::core::game::shogi::shogi_engine::Piece;
pub use crate::core::game::shogi::shogi_engine::ShogiGame;
// UNIMPLEMENTED: project import `core.game.shogi.shogi_engine` has unresolved symbol(s): Color, PieceType (core/game/shogi/cog.py:19:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.shogi.cog"))
}

pub const GAME_ID: &str = "shogi";

// UNIMPLEMENTED: function `record_win` has unannotated parameter(s): s, winner (core/game/shogi/cog.py:27:0)

pub const COLOR: i64 = 9127187;

pub const RECRUIT_SECONDS: i64 = 45;

pub const TURN_SECONDS: i64 = 90;

pub const SQUARE_SIZE: i64 = 68;

pub const MARGIN: i64 = 140;

pub fn __data_BOARD_SIZE() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 9 * SQUARE_SIZE)
}

pub fn __data_IMG_W() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __data_BOARD_SIZE() + 2 * MARGIN)
}

pub fn __data_IMG_H() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __data_BOARD_SIZE() + 2 * MARGIN)
}

pub const PAGE_NEXT_VALUE: &str = "__next_page__";

pub const PAGE_PREV_VALUE: &str = "__prev_page__";

// UNIMPLEMENTED: function `make_labels` has unannotated parameter(s): positions (core/game/shogi/cog.py:59:0)

pub fn __data_SHOGI_VALUES() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ PieceType.PAWN: 100, PieceType.LANCE: 300, PieceType.KNIGHT: 350, PieceType.SILVER: 500, PieceType.GOLD: 600, PieceType.BISHOP: 800, PieceType.ROOK: 1000, PieceType.KING: 20000 }))
}

// UNIMPLEMENTED: function `_is_forced_promotion` has unannotated parameter(s): piece, to_rank (core/game/shogi/cog.py:82:0)

// UNIMPLEMENTED: function `_shogi_candidates` has unannotated parameter(s): game (core/game/shogi/cog.py:98:0)

// UNIMPLEMENTED: function `_shogi_eval` has unannotated parameter(s): game, side (core/game/shogi/cog.py:118:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): game, difficulty (core/game/shogi/cog.py:130:0)

pub fn __global__SHOGI_BG_CACHE() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: function _shogi_background: return type annotation has no Rust equivalent in v1 (core/game/shogi/cog.py:160:0)

// UNIMPLEMENTED: return type of `_piece_font` cannot be determined uniquely from its return statements (core/game/shogi/cog.py:195:0)

// UNIMPLEMENTED: function _draw_piece_base: return type annotation has no Rust equivalent in v1 (core/game/shogi/cog.py:208:0)

// UNIMPLEMENTED: function _draw_piece: return type annotation has no Rust equivalent in v1 (core/game/shogi/cog.py:229:0)

pub fn __data__PIECE_TEXT() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ PieceType.ROOK: "飛", PieceType.BISHOP: "角", PieceType.GOLD: "金", PieceType.SILVER: "銀", PieceType.KNIGHT: "桂", PieceType.LANCE: "香", PieceType.PAWN: "歩" }))
}

pub fn __data__PIECE_TEXT_PROMOTED() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ PieceType.ROOK: "龍", PieceType.BISHOP: "馬", PieceType.SILVER: "成銀", PieceType.KNIGHT: "成桂", PieceType.LANCE: "成香", PieceType.PAWN: "と金" }))
}

pub struct ShogiRenderer {
    pub font_label: Option<Value>,
    pub font_hand: Option<Value>,
    pub cache: Value,
}
impl ShogiRenderer {
    pub fn new() -> Self {
        let mut __this = Self {
            font_label: None,
            font_hand: None,
            cache: serde_json::Value::Null,
        };
        __this.font_label = Some(serde_json::json!(
            ImageFont.truetype(format!("{}", DEFAULT_FONT_PATH), 16)
        ));
        __this.font_hand = Some(serde_json::json!(
            ImageFont.truetype(format!("{}", DEFAULT_FONT_PATH), 18)
        ));
        __this.cache = serde_json::json!({});
        __this
    }
    pub fn _piece_img<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_piece_img` return type annotation has no Rust equivalent")
    }
    pub fn render<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `render` has unannotated parameter `labels`")
    }
    pub fn _hand<__T0, __T1, __T2, __T3, __T4>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
    ) {
        todo!("UNIMPLEMENTED: method `_hand` has unannotated parameter `draw`")
    }
}

// UNIMPLEMENTED: function serialize_shogi_game: return type annotation has no Rust equivalent in v1 (core/game/shogi/cog.py:330:0)

// UNIMPLEMENTED: function `deserialize_shogi_game` has unannotated parameter(s): data (core/game/shogi/cog.py:346:0)

// UNIMPLEMENTED: class ShogiSession: field `channel_id` has no usable type annotation (from the __init__ parameter) (core/game/shogi/cog.py:372:0)

// UNIMPLEMENTED: function `_board_panel` has unannotated parameter(s): timeout (core/game/shogi/cog.py:392:0)

// UNIMPLEMENTED: class ShogiMoveSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/shogi/cog.py:397:0)

// UNIMPLEMENTED: class ShogiMovePanel: inheritance from GamePanelView is not supported in v1 (core/game/shogi/cog.py:422:0)

// UNIMPLEMENTED: class ShogiPromotePanel: inheritance from GamePanelView is not supported in v1 (core/game/shogi/cog.py:453:0)

// UNIMPLEMENTED: class ShogiHandButton: inheritance from discord.ui.Button is not supported in v1 (core/game/shogi/cog.py:482:0)

// UNIMPLEMENTED: class ShogiCancelButton: inheritance from discord.ui.Button is not supported in v1 (core/game/shogi/cog.py:491:0)

// UNIMPLEMENTED: class ShogiCoordinateModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/shogi/cog.py:500:0)

// UNIMPLEMENTED: class ShogiCoordinateButton: inheritance from discord.ui.Button is not supported in v1 (core/game/shogi/cog.py:518:0)

// UNIMPLEMENTED: class Shogi: inheritance from commands.Cog is not supported in v1 (core/game/shogi/cog.py:527:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/shogi/cog.py:918:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut ASSET_DIR = asset_path(vec!["shogi".to_string()]);
    let mut MOVE_LABELS = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        .chars()
        .map(|__c| __c.to_string())
        .collect::<Vec<_>>();
    let (mut _PIECE_BASE_W, mut _PIECE_BASE_H) = (248, 288);
    // UNIMPLEMENTED: annotated assignment `_PIECE_FONT_CACHE` has an unsupported type annotation (core/game/shogi/cog.py:192:0)
    let mut ShogiMoveView = ShogiMovePanel;
    let mut ShogiPromoteView = ShogiPromotePanel;
}
