//! 神経衰弱: 裏向きのカード（ボタン）を 2 枚ずつめくって、同じ絵のペアを集めるゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「神経衰弱」から募集する（GameHub が start_recruit を呼ぶ）。
//! - カードは 24 枚（12 ペア）。Discord の 1 メッセージのボタン上限 25 個に収まるよう 5・5・5・5・4 で並べる。
//! - 1〜6 人。参加順に手番。そろえば得点してもう一度、外れたら少し見せてから裏に戻して次の人へ。
//! - 手番の時間切れでは core/autoplay.take_idle_turn で代わりにめくる（サーバー設定でオフなら手番を飛ばす）。
//! - 全部そろったら、ペアの数が一番多い人の勝ち（同点は全員勝ち）。
//!   勝利数は core/game/hub/party_ranking.py に記録する（2 人以上の勝負のときだけ。ひとり遊びは数えない）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:12:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:17:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:18:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:21:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:24:0)

const GAME_ID: &str = "shinkei";

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 30;

const TURN_SECONDS: i64 = 30;

const REVEAL_SECONDS: i64 = 2;

const MIN_PLAYERS: i64 = 1;

const MAX_PLAYERS: i64 = 6;

const PAIRS: i64 = 12;

const ROW_SIZES: (i64, i64, i64, i64, i64) = (5, 5, 5, 5, 4);

const BACK: &str = "?";

// UNIMPLEMENTED: function deal: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:40:0)

fn row_of(index: i64) -> i64 {
    let mut total = 0;
    for (row, size) in enumerate(ROW_SIZES) {
        total += size;
        if index < total {
            return row;
        }
    }
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:52:4)
    panic!("raise");
}

// UNIMPLEMENTED: class ShinkeiGame: field `cards` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:55:0)

// UNIMPLEMENTED: class CardButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:115:0)

// UNIMPLEMENTED: class BoardView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:131:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:153:0)

// UNIMPLEMENTED: class Shinkei: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:177:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    let mut SYMBOLS = tuple("ABCDEFGHIJKL");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shinkei/cog.py:442:0)
}
