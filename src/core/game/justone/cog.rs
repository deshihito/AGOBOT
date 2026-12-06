//! 「ひとことヒント」（Just One 系の協力ワードゲーム）。
//!
//! 盤面表現: お題・ヒントはテキスト情報のみで盤面性が無いため、V2 Container の
//! 構造化テキストで表示する（画像化は更新頻度に見合わない。判断は実装ログ参照）。
//! 秘匿: お題は回答者以外にだけ ephemeral で見せ、ヒント提出はモーダル。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:9:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:16:0)

// UNIMPLEMENTED: import core.game.justone.justone (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:17:0)

const GAME_ID: &str = "justone";

const RECRUIT_SECONDS: i64 = 60;

const HINT_SECONDS: i64 = 60;

const GUESS_SECONDS: i64 = 60;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 8;

// UNIMPLEMENTED: class HintModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:29:0)

// UNIMPLEMENTED: class GuessModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:46:0)

// UNIMPLEMENTED: class JustOne: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:58:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/justone/cog.py:239:0)
}
