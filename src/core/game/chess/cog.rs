//! /game のチェス（2人対戦、提供されたスプライトシートを使用）。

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

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// import pathlib (mapped)

pub use crate::core::paths::asset_path;
// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH (core/game/chess/cog.py:7:0)

pub use crate::core::support::emojis::LEFT;
pub use crate::core::support::emojis::RIGHT;

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/chess/cog.py:10:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/chess/cog.py:11:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/chess/cog.py:12:0)

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, board_image_panel, safe_delete, paginate_labels (core/game/chess/cog.py:16:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.chess.cog"))
}

pub const GAME_ID: &str = "chess";

// UNIMPLEMENTED: function `record_win` has unannotated parameter(s): g, winner_side (core/game/chess/cog.py:24:0)

// UNIMPLEMENTED: function `record_draw` has unannotated parameter(s): g (core/game/chess/cog.py:44:0)

pub const COLOR: i64 = 7294519;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 90;

pub const PAGE_NEXT_VALUE: &str = "__next_page__";

pub const PAGE_PREV_VALUE: &str = "__prev_page__";

pub const BACK_RANK: &str = "RNBQKBNR";

pub fn __data_DIRECTIONS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "B": ((1, 1), (1, -1), (-1, 1), (-1, -1)), "R": ((1, 0), (-1, 0), (0, 1), (0, -1)), "Q": ((1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)) }))
}

// UNIMPLEMENTED: function `page_options` has unannotated parameter(s): page_labels, page, total_pages (core/game/chess/cog.py:79:0)

// UNIMPLEMENTED: function `inside` has unannotated parameter(s): r, c (core/game/chess/cog.py:90:0)

// UNIMPLEMENTED: function `color_of` has unannotated parameter(s): piece (core/game/chess/cog.py:94:0)

// UNIMPLEMENTED: function `clone_board` has unannotated parameter(s): board (core/game/chess/cog.py:98:0)

// UNIMPLEMENTED: function `pseudo_moves` has unannotated parameter(s): board, row, col, ep (core/game/chess/cog.py:102:0)

// UNIMPLEMENTED: function `king_pos` has unannotated parameter(s): board, side (core/game/chess/cog.py:152:0)

// UNIMPLEMENTED: function `attacked` has unannotated parameter(s): board, square, by_side (core/game/chess/cog.py:157:0)

// UNIMPLEMENTED: function `in_check` has unannotated parameter(s): board, side (core/game/chess/cog.py:172:0)

pub const _ROOK_HOME: &[((i64, i64), &str)] =
    &[((7, 7), "K"), ((7, 0), "Q"), ((0, 7), "k"), ((0, 0), "q")];

pub const _KING_RIGHTS: &[(&str, (&str, &str))] = &[("K", ("K", "Q")), ("k", ("k", "q"))];

// UNIMPLEMENTED: function `derive_castling` has unannotated parameter(s): board (core/game/chess/cog.py:181:0)

// UNIMPLEMENTED: function `updated_castling` has unannotated parameter(s): castling, board, move (core/game/chess/cog.py:197:0)

// UNIMPLEMENTED: function `next_ep_square` has unannotated parameter(s): board, move (core/game/chess/cog.py:213:0)

// UNIMPLEMENTED: function `_castling_moves` has unannotated parameter(s): board, side, castling (core/game/chess/cog.py:222:0)

// UNIMPLEMENTED: function `legal_moves` has unannotated parameter(s): board, side, castling, ep (core/game/chess/cog.py:248:0)

pub const PIECE_VALUES: &[(&str, i64)] = &[
    ("P", 100),
    ("N", 320),
    ("B", 330),
    ("R", 500),
    ("Q", 900),
    ("K", 20000),
];

// UNIMPLEMENTED: function `apply_move` has unannotated parameter(s): board, move, ep (core/game/chess/cog.py:267:0)

// UNIMPLEMENTED: function `evaluate` has unannotated parameter(s): board, side, castling, ep (core/game/chess/cog.py:292:0)

// UNIMPLEMENTED: function `_minimax` has unannotated parameter(s): board, side_to_move, ai_side, depth, alpha, beta, castling, ep (core/game/chess/cog.py:313:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board, side, difficulty, castling, ep (core/game/chess/cog.py:340:0)

// UNIMPLEMENTED: function `move_label` has unannotated parameter(s): index (core/game/chess/cog.py:355:0)

// UNIMPLEMENTED: function `turn_description` has unannotated parameter(s): g (core/game/chess/cog.py:359:0)

// UNIMPLEMENTED: function `build_sprites` has unannotated parameter(s): sheet (core/game/chess/cog.py:367:0)

// UNIMPLEMENTED: function `render_board` has unannotated parameter(s): board, labels, selected (core/game/chess/cog.py:380:0)

// UNIMPLEMENTED: class ChessGame: field `board` has no usable type annotation (from the __init__ parameter) (core/game/chess/cog.py:409:0)

// UNIMPLEMENTED: function `_board_panel` has unannotated parameter(s): timeout (core/game/chess/cog.py:437:0)

// UNIMPLEMENTED: class ChessMoveSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/chess/cog.py:442:0)

// UNIMPLEMENTED: class ChessMovePanel: inheritance from GamePanelView is not supported in v1 (core/game/chess/cog.py:456:0)

// UNIMPLEMENTED: class Chess: inheritance from commands.Cog is not supported in v1 (core/game/chess/cog.py:471:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/chess/cog.py:730:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
    let mut ASSET = asset_path(vec!["chess".to_string(), "IMG_4904.png".to_string()]);
    let mut MOVE_LABELS = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
        .chars()
        .map(|__c| __c.to_string())
        .collect::<Vec<_>>();
    let mut START_BOARD = vec![
        BACK_RANK
            .to_lowercase()
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>(),
        "pppppppp"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>(),
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        "PPPPPPPP"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>(),
        BACK_RANK
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>(),
    ];
    let mut ChessMoveView = ChessMovePanel;
}
