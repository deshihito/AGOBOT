//! にょっきゲーム（元ネタ: たけのこニョッキ）。
//!
//! 宣言はボタンではなく、対戦を開始したチャンネルでの実際の発言で行う。
//! 「数字＋ニョッキ」の全文一致（core/game/nyokki/nyokki.py の
//! ``parse_declaration``）を宣言として拾い、最初の宣言へのリアクションと
//! 状態パネルの編集で進行を表示する。CPU の宣言は Bot がそのチャンネルに
//! 実際に発言する形にする。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:11:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:12:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:15:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:18:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:19:0)

// UNIMPLEMENTED: import core.game.nyokki.nyokki (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:26:0)

const GAME_ID: &str = "nyokki";

const RECRUIT_SECONDS: i64 = 60;

const POLL_SECONDS: f64 = 0.25;

const ROUND_NOTICE_SECONDS: i64 = 4;

const CHANT: &str = "たけのこ、たけのこ、ニョッキッキ！";

const REACTION_FIRST: &str = "🌱";

const REACTION_COLLISION: &str = "💥";

const REACTION_WRONG: &str = "❌";

// UNIMPLEMENTED: class _Match: field `channel` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:50:0)

// UNIMPLEMENTED: class Nyokki: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:64:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut CPU_ID_BASE = -1000;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/nyokki/cog.py:364:0)
}
