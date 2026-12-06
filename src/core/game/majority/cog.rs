//! マジョリティ連想ゲーム（みんなの答えを合わせるゲーム）。
//!
//! お題に全員が答えを出し、同じ答えを書いた人数が多いほど得点になる。
//! 進行と集計は core/game/majority/majority.py。最終の最上位は party_ranking に記録。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:7:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:9:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:17:0)

// UNIMPLEMENTED: import core.game.majority.majority (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:18:0)

const GAME_ID: &str = "majority";

const ROUNDS: i64 = 5;

const ANSWER_SECONDS: i64 = 45;

const RECRUIT_SECONDS: i64 = 60;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 99;

// UNIMPLEMENTED: class AnswerModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:32:0)

// UNIMPLEMENTED: class AnswerPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:47:0)

// UNIMPLEMENTED: class Majority: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:67:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("majority");
    let mut AnswerView = AnswerPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/majority/cog.py:171:0)
}
