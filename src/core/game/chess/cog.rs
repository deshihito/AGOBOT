//! /game のチェス（2人対戦、提供されたスプライトシートを使用）。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:2:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:3:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:4:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:5:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:7:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:8:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:10:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:11:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:12:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:16:0)

const GAME_ID: &str = "chess";

const COLOR: i64 = 7294519;

const RECRUIT_SECONDS: i64 = 30;

const TURN_SECONDS: i64 = 90;

const PAGE_NEXT_VALUE: &str = "__next_page__";

const PAGE_PREV_VALUE: &str = "__prev_page__";

const BACK_RANK: &str = "RNBQKBNR";

// UNIMPLEMENTED: function page_options: parameter `page_labels` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:79:0)

// UNIMPLEMENTED: function inside: parameter `r` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:90:0)

// UNIMPLEMENTED: function color_of: parameter `piece` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:94:0)

// UNIMPLEMENTED: function clone_board: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:98:0)

// UNIMPLEMENTED: function pseudo_moves: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:102:0)

// UNIMPLEMENTED: function king_pos: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:152:0)

// UNIMPLEMENTED: function attacked: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:157:0)

// UNIMPLEMENTED: function in_check: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:172:0)

const _ROOK_HOME: &[((i64, i64), &str)] =
    &[((7, 7), "K"), ((7, 0), "Q"), ((0, 7), "k"), ((0, 0), "q")];

const _KING_RIGHTS: &[(&str, (&str, &str))] = &[("K", ("K", "Q")), ("k", ("k", "q"))];

// UNIMPLEMENTED: function derive_castling: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:181:0)

// UNIMPLEMENTED: function updated_castling: parameter `castling` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:197:0)

// UNIMPLEMENTED: function next_ep_square: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:213:0)

// UNIMPLEMENTED: function _castling_moves: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:222:0)

// UNIMPLEMENTED: function legal_moves: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:248:0)

const PIECE_VALUES: &[(&str, i64)] = &[
    ("P", 100),
    ("N", 320),
    ("B", 330),
    ("R", 500),
    ("Q", 900),
    ("K", 20000),
];

// UNIMPLEMENTED: function apply_move: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:267:0)

// UNIMPLEMENTED: function evaluate: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:292:0)

// UNIMPLEMENTED: function _minimax: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:313:0)

// UNIMPLEMENTED: function choose_ai_move: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:340:0)

// UNIMPLEMENTED: function move_label: parameter `index` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:355:0)

// UNIMPLEMENTED: function turn_description: parameter `g` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:359:0)

// UNIMPLEMENTED: function build_sprites: parameter `sheet` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:367:0)

// UNIMPLEMENTED: function render_board: parameter `board` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:380:0)

// UNIMPLEMENTED: class ChessGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:409:0)

// UNIMPLEMENTED: function _board_panel: parameter `timeout` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:437:0)

// UNIMPLEMENTED: class ChessMoveSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:442:0)

// UNIMPLEMENTED: class ChessMovePanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:456:0)

// UNIMPLEMENTED: class Chess: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:471:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:24:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:44:0)
    let mut ASSET = asset_path("chess", "IMG_4904.png");
    let mut MOVE_LABELS = tuple("123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz");
    let mut START_BOARD = vec![
        list(BACK_RANK.to_lowercase()),
        list("pppppppp"),
        (0..4).iter().map(|_| list("........")).collect(),
        list("PPPPPPPP"),
        list(BACK_RANK),
    ];
    let mut DIRECTIONS = HashMap::from([
        ("B", ((1, 1), (1, -1), (-1, 1), (-1, -1))),
        ("R", ((1, 0), (-1, 0), (0, 1), (0, -1))),
        (
            "Q",
            (
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
            ),
        ),
    ]);
    let mut ChessMoveView = ChessMovePanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/chess/cog.py:730:0)
}
