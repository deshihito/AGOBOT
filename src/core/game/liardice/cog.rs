//! 「ライアーズダイス」（Perudo 系の伝統ダイスブラフゲーム）。
//!
//! 盤面表現: 状態は「各人の残りダイス数・現在の宣言・手番」だけで空間性が
//! ないため V2 構造化テキスト（判断は実装ログ参照）。自分のダイスは
//! ephemeral でのみ表示する。宣言は個数/値のセレクト、判定はボタン。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:11:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:12:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:15:0)

// UNIMPLEMENTED: import core.game.liardice.liardice (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:16:0)

const GAME_ID: &str = "liardice";

const RECRUIT_SECONDS: i64 = 60;

const MIN_PLAYERS: i64 = 2;

const MAX_PLAYERS: i64 = 6;

const FACE_EMOJI: &[(i64, &str)] = &[(1, "⚀"), (2, "⚁"), (3, "⚂"), (4, "⚃"), (5, "⚄"), (6, "⚅")];

fn dice_text(dice: Vec<i64>) -> String {
    {
        let mut __v = dice.clone();
        __v.sort();
        __v
    }
    .iter()
    .map(|d| {
        format!(
            "{}",
            FACE_EMOJI
                .iter()
                .find(|(k, _)| *k == *d)
                .map(|(_, v)| *v)
                .unwrap()
        )
    })
    .collect()
    .join(" ")
}

fn status_text(game: LiarDiceGame) -> String {
    let mut lines = vec![];
    for uid in game.players {
        let mut count = game.dice_count[(uid) as usize];
        let mut mark = if count <= 0 {
            "💀脱落"
        } else {
            format!("🎲×{}", count)
        };
        lines.push(format!("<@{}>: {}", uid, mark));
    }
    if game.bid != () {
        (count, face) = game.bid;
        lines.push(format!(
            "
現在の宣言: <@{}> が「{}の目が{}個」",
            game.bidder, face, count
        ));
    } else {
        lines.push("\nまだ宣言がありません。".to_string());
    }
    if !game.finished {
        lines.push(format!("手番は <@{}> です。", game.current));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class BidView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:49:0)

// UNIMPLEMENTED: class LiarDice: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:91:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("liardice");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/liardice/cog.py:234:0)
}
