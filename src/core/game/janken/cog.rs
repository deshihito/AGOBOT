//! じゃんけん: チャンネルのみんなで（または Bot と）遊ぶじゃんけん。
//!
//! - スラッシュコマンドは増やさず、/game の「じゃんけん」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 手はボタンで選び、返事は本人にだけ見える（ephemeral）。全員そろうか時間切れで一斉に公開する。
//! - 参加者が 1 人だけなら Bot が相手になる。
//! - 3 種類の手がそろう／全員同じ手のときは「あいこ」で、同じ人でもう一度。
//!   勝った手の人だけが残り、最後の 1 人が勝ち。時間内に出さなかった人は負け。
//! - 勝利数は core/game/hub/party_ranking.py に記録する（人間 2 人以上の勝負のときだけ。Bot 戦は数えない）。
//! - 放置した人の手を代わりに出す共通の仕組み（Lunancy さん担当）ができたら ``auto_hand`` を差し替えて使える。
//! - 賭け金は開始時に参加者から預かり、精算までメモリ上の ``escrow`` に置かれる。
//!   預かりは都度 data/janken_escrow.json の台帳にも記録し、精算前に Bot が
//!   再起動したら起動時に台帳から全額返金する（ポーカーのチップ台帳と同じ考え方）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:15:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:17:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:19:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:22:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:24:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:25:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:26:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:27:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:28:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:29:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:30:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:31:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:33:0)

const GAME_ID: &str = "janken";

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 30;

const HAND_SECONDS: i64 = 20;

const MAX_PLAYERS: i64 = 10;

const MAX_ROUNDS: i64 = 20;

const BOT_ID: i64 = 0;

const HANDS: (&str, &str, &str) = ("rock", "scissors", "paper");

const HAND_LABELS: &[(&str, &str)] = &[
    ("rock", "✊ グー"),
    ("scissors", "✌ チョキ"),
    ("paper", "✋ パー"),
];

const BEATS: &[(&str, &str)] = &[
    ("rock", "scissors"),
    ("scissors", "paper"),
    ("paper", "rock"),
];

// UNIMPLEMENTED: function judge: parameter `choices` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:52:0)

// UNIMPLEMENTED: function auto_hand: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:62:0)

fn escrow_path() -> Path {
    std::path::PathBuf::from(
        os.environ.get("JANKEN_ESCROW_PATH") || data_paths.data_path("janken_escrow.json"),
    )
}

// UNIMPLEMENTED: class EscrowLedger: field `path` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:74:0)

// UNIMPLEMENTED: class JankenGame: field `phase` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:148:0)

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:169:0)

// UNIMPLEMENTED: function _janken_join_hook: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:192:0)

// UNIMPLEMENTED: class HandPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:201:0)

// UNIMPLEMENTED: class Janken: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:236:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    let mut HandView = HandPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/janken/cog.py:446:0)
}
