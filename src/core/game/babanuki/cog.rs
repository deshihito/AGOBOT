//! ババ抜き: 同じ数字のペアを捨てていき、最後にジョーカーを持っていた人が負け。
//!
//! - スラッシュコマンドは増やさず、/game の「ババ抜き」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 2〜6 人。1 人だけなら Bot が相手をする。絵文字は使わず、カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。
//! - 配ったらペアを自動で捨てる。手番の人は、次の人（手札が残っている人）の手札から位置のボタンで 1 枚引く。
//!   引く前に相手の手札は混ぜるので、ボタンは位置だけで中身は分からない。そろったら自動で捨てる。
//! - 自分の手札は「手札を見る」で本人にだけ表示する。手札と、引く相手の手札
//!   （裏面の並びだけ）は共通基盤（core/game/hub/board_image.py）のカード画像でも表示する。
//! - 手番は 30 秒。時間切れは core/autoplay.take_idle_turn で代わりに引く（代打ちがオフでもゲームが止まらないよう
//!   ランダムに引く）。
//! - 最初に手札がなくなった人の勝ち。勝利数は core/game/hub/party_ranking.py に記録する（人間 2 人以上のときだけ）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:15:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:16:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:17:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:18:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:20:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:21:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:23:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:24:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:25:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:26:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:28:0)

const GAME_ID: &str = "babanuki";

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 30;

const TURN_SECONDS: i64 = 30;

const BOT_SECONDS: i64 = 1;

const MIN_PLAYERS: i64 = 2;

const MAX_PLAYERS: i64 = 6;

const BOT_ID: i64 = 0;

const JOKER: &str = "JOKER";

const SUITS: &str = "SHDC";

const RANKS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
);

// UNIMPLEMENTED: function make_deck: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:46:0)

fn rank(card: String) -> String {
    if card == JOKER {
        JOKER.to_string()
    } else {
        card[unimplemented!()]
    }
    .to_string()
}

// UNIMPLEMENTED: function card_spec_of: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:55:0)

// UNIMPLEMENTED: function hand_file: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:60:0)

// UNIMPLEMENTED: function backs_file: parameter `filename` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:65:0)

// UNIMPLEMENTED: function discard_pairs: parameter `hand` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:72:0)

// UNIMPLEMENTED: function deal: parameter `player_ids` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:91:0)

// UNIMPLEMENTED: class BabanukiGame: field `loser` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:100:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:169:0)

// UNIMPLEMENTED: class PickButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:191:0)

// UNIMPLEMENTED: class HandButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:200:0)

// UNIMPLEMENTED: class TurnView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:209:0)

// UNIMPLEMENTED: class Babanuki: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:237:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/babanuki/cog.py:469:0)
}
