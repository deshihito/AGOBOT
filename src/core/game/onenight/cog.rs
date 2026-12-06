//! ワンナイト人狼（3〜6人・約5分）。
//!
//! 夜フェーズ1回（役職アクション）→ 議論 → 投票 → 処刑で決着する
//! 本編人狼の短縮版。ロジックは core/game/onenight/onenight.py、勝者は party_ranking に
//! "onenight" として記録される。本編人狼（cogs/jinrou.py）とは別ゲーム。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:11:0)

// UNIMPLEMENTED: import core.general.user_names (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:12:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:16:0)

// UNIMPLEMENTED: import core.game.onenight.onenight (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:17:0)

const GAME_ID: &str = "onenight";

const RECRUIT_SECONDS: i64 = 60;

const NIGHT_SECONDS: i64 = 90;

const DISCUSS_SECONDS: i64 = 120;

const VOTE_SECONDS: i64 = 60;

// UNIMPLEMENTED: class Runtime: field `acted` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:31:0)

// UNIMPLEMENTED: function _name: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:38:0)

// UNIMPLEMENTED: class SeerSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:44:0)

// UNIMPLEMENTED: class RobberSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:68:0)

// UNIMPLEMENTED: class NightPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:89:0)

// UNIMPLEMENTED: class SkipPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:128:0)

// UNIMPLEMENTED: class VotePanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:148:0)

// UNIMPLEMENTED: class VoteSelect: inheritance from discord.ui.Select is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:158:0)

// UNIMPLEMENTED: class OneNight: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:172:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("onenight");
    let mut NightView = NightPanel;
    let mut SkipView = SkipPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/onenight/cog.py:265:0)
}
