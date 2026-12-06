//! 「星か爆弾か」（Skull 系ブラフ＆競りゲーム）。
//!
//! 盤面表現: 各人の山はディスク画像で示す（2026-11-08 の残存ギャップ対応で
//! テキストから画像化）。画像に渡すのは伏せディスクの「枚数」と公開済みの
//! めくれ結果だけ で、中身は最後まで共有面に出ない（秘匿の構造担保）。
//! 操作フェーズごとにパネルを差し替える（配置/競り/めくり）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:18:0)

// UNIMPLEMENTED: import core.game.hoshi.hoshi (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:19:0)

const GAME_ID: &str = "hoshi";

const RECRUIT_SECONDS: i64 = 60;

const PHASE_SECONDS: i64 = 120;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 6;

fn status_text(game: HoshiGame) -> String {
    let mut lines = vec![];
    for uid in game.players {
        let mut mark = if game.eliminated.contains(&uid) {
            "💀脱落"
        } else {
            format!(
                "成功{}/2・残り{}枚",
                game.wins[(uid) as usize],
                sum(game.owned[(uid) as usize].values())
                    + (game.stacks[(uid) as usize].len() as i64)
            )
        };
        lines.push(format!(
            "<@{}>: 伏せ{}枚（{}）",
            uid,
            (game.stacks[(uid) as usize].len() as i64),
            mark
        ));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: function board_rows: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:40:0)

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:58:0)

// UNIMPLEMENTED: class Hoshi: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:66:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("hoshi");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hoshi/cog.py:282:0)
}
