//! ハイ＆ロー（ソロ・ストリーク型）。
//!
//! 今見えているカードより、次にめくるカードが高いか低いかを当て続ける。
//! 同点は引き分け: その札を今のカードにしてストリークを維持したまま、
//! 「続ける／ここでやめる」をボタンで選べる（2026-11-07 仕様変更。
//! 変更前は同点=外れだった）。連続正解数が記録（core/game/hub/game_records.py
//! の highlow）に残る。賭け要素はない。パネルは Components V2。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:10:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:11:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:14:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:18:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:19:0)

// UNIMPLEMENTED: import core.game.highlow.highlow (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:20:0)

// UNIMPLEMENTED: import core.support.auto_defer (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:21:0)

const GAME_ID: &str = "highlow";

const _SUIT_TO_LETTER: &[(&str, &str)] = &[("♠", "S"), ("♥", "H"), ("♦", "D"), ("♣", "C")];

const IMAGE_NAME: &str = "highlow_cards.png";

const TIE_SECONDS: i64 = 120;

// UNIMPLEMENTED: function card_spec_of: parameter `card` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:42:0)

// UNIMPLEMENTED: function state_file: parameter `prev` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:48:0)

// UNIMPLEMENTED: function game_text: parameter `user` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:58:0)

// UNIMPLEMENTED: class HighLowPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:67:0)

// UNIMPLEMENTED: class HighLow: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:188:0)

fn main() {
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:24:0)
    let mut HighLowView = HighLowPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/highlow/cog.py:216:0)
}
