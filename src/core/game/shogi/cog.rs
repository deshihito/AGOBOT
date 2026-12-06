//! /game の将棋（2人対戦、セレクト・座標入力、手駒・二歩対応）。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:2:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:3:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:4:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:5:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:6:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:8:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:9:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:16:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:17:0)

// UNIMPLEMENTED: import core.game.shogi.shogi_engine (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:19:0)

const GAME_ID: &str = "shogi";

const COLOR: i64 = 9127187;

const RECRUIT_SECONDS: i64 = 45;

const TURN_SECONDS: i64 = 90;

const SQUARE_SIZE: i64 = 68;

const MARGIN: i64 = 140;

const PAGE_NEXT_VALUE: &str = "__next_page__";

const PAGE_PREV_VALUE: &str = "__prev_page__";

// UNIMPLEMENTED: function make_labels: parameter `positions` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:59:0)

// UNIMPLEMENTED: function _is_forced_promotion: parameter `piece` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:82:0)

// UNIMPLEMENTED: function _shogi_candidates: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:98:0)

// UNIMPLEMENTED: function _shogi_eval: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:118:0)

// UNIMPLEMENTED: function choose_ai_move: parameter `game` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:130:0)

// UNIMPLEMENTED: function _shogi_background: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:160:0)

// UNIMPLEMENTED: function _piece_font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:195:0)

// UNIMPLEMENTED: function _draw_piece_base: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:208:0)

// UNIMPLEMENTED: function _draw_piece: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:229:0)

// UNIMPLEMENTED: class ShogiRenderer: field `font_label` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:258:0)

// UNIMPLEMENTED: function serialize_shogi_game: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:330:0)

// UNIMPLEMENTED: function deserialize_shogi_game: parameter `data` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:346:0)

// UNIMPLEMENTED: class ShogiSession: field `channel_id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:372:0)

// UNIMPLEMENTED: function _board_panel: parameter `timeout` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:392:0)

// UNIMPLEMENTED: class ShogiMoveSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:397:0)

// UNIMPLEMENTED: class ShogiMovePanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:422:0)

// UNIMPLEMENTED: class ShogiPromotePanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:453:0)

// UNIMPLEMENTED: class ShogiHandButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:482:0)

// UNIMPLEMENTED: class ShogiCancelButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:491:0)

// UNIMPLEMENTED: class ShogiCoordinateModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:500:0)

// UNIMPLEMENTED: class ShogiCoordinateButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:518:0)

// UNIMPLEMENTED: class Shogi: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:527:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:27:0)
    let mut ASSET_DIR = asset_path("shogi");
    let mut BOARD_SIZE = 9 * SQUARE_SIZE;
    let mut IMG_W = BOARD_SIZE + 2 * MARGIN;
    let mut IMG_H = BOARD_SIZE + 2 * MARGIN;
    let mut MOVE_LABELS = tuple("123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    let mut SHOGI_VALUES = HashMap::from([
        (PieceType.PAWN, 100),
        (PieceType.LANCE, 300),
        (PieceType.KNIGHT, 350),
        (PieceType.SILVER, 500),
        (PieceType.GOLD, 600),
        (PieceType.BISHOP, 800),
        (PieceType.ROOK, 1000),
        (PieceType.KING, 20000),
    ]);
    let mut _SHOGI_BG_CACHE = ();
    (_PIECE_BASE_W, _PIECE_BASE_H) = (248, 288);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:192:0)
    let mut _PIECE_TEXT = HashMap::from([
        (PieceType.ROOK, "飛"),
        (PieceType.BISHOP, "角"),
        (PieceType.GOLD, "金"),
        (PieceType.SILVER, "銀"),
        (PieceType.KNIGHT, "桂"),
        (PieceType.LANCE, "香"),
        (PieceType.PAWN, "歩"),
    ]);
    let mut _PIECE_TEXT_PROMOTED = HashMap::from([
        (PieceType.ROOK, "龍"),
        (PieceType.BISHOP, "馬"),
        (PieceType.SILVER, "成銀"),
        (PieceType.KNIGHT, "成桂"),
        (PieceType.LANCE, "成香"),
        (PieceType.PAWN, "と金"),
    ]);
    let mut ShogiMoveView = ShogiMovePanel;
    let mut ShogiPromoteView = ShogiPromotePanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shogi/cog.py:918:0)
}
