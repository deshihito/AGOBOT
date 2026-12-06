//! 「うそ答えクイズ」（Fibbage 系）。
//!
//! 盤面表現: 盤面を持たない文章ゲームのため V2 構造化テキストのみ（画像化対象外。
//! 判断は実装ログ参照）。嘘の提出はモーダル、投票はボタン式の選択肢
//! （選択肢ボタンは最大8人+本物=9個まで＝2行に収まるよう上限人数で担保）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:9:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:12:0)

// UNIMPLEMENTED: import core.general.user_names (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:17:0)

// UNIMPLEMENTED: import core.game.liequiz.liequiz (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:18:0)

const GAME_ID: &str = "liequiz";

const RECRUIT_SECONDS: i64 = 60;

const LIE_SECONDS: i64 = 45;

const VOTE_SECONDS: i64 = 30;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 8;

// UNIMPLEMENTED: class LieModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:32:0)

// UNIMPLEMENTED: class LieQuiz: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:52:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("liequiz");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liequiz/cog.py:199:0)
}
