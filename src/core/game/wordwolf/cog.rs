//! ワードウルフ: 1 人だけ違うお題を持つ「ウルフ」を、会話から見つけ出すゲーム。
//!
//! - 状態はチャンネルごとの WordWolfSession で持ち、Cog は channel_id -> session の
//!   dict だけを持つ。以前は Cog の単一フィールド（self.game_running 等）だったため、
//!   Bot 全体で同時に 1 ゲームしか開けなかった。
//! - 募集の 60 秒待ちと本編タイマー（1 分ごとの経過報告）はセッション側が担う。
//! - ルール・お題・勝利数記録（core/game/hub/party_ranking.py）の挙動は従来どおり。

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:10:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:11:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:15:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:17:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:18:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:19:0)

const RECRUIT_SECONDS: i64 = 60;

const CHAT_MINUTES: i64 = 5;

const LIST_NAMES: &[(&str, &str)] = &[
    ("standard", "標準"),
    ("starail", "崩壊：スターレイル"),
    ("genshin", "原神"),
];

// UNIMPLEMENTED: class WordWolfSession: field `cog` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:32:0)

// UNIMPLEMENTED: class CustomWordWolf: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:164:0)

// UNIMPLEMENTED: class CheckWordPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:323:0)

fn main() {
    party_ranking.register("wordwolf");
    let mut logger = logging::getLogger(__name__);
    let mut _RNG = random::SystemRandom();
    let mut CheckWordView = CheckWordPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordwolf/cog.py:350:0)
}
