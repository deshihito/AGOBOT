//! 「花火大会」（Hanabi 系の協力カードゲーム）。
//!
//! 盤面表現: 場の山・他人の手札はタイル状の視覚情報なので、PIL タイル画像
//! （core/board_image.render_tiles）で共有パネルに表示し、手番ごとに
//! edit_message_v2（添付再送つき）で差し替える。自分の手札の実物は誰にも
//! （本人にも）出さず、「盤面を見る」ephemeral では他人手札＋自分の
//! ヒント情報だけを V2 テキストで本人に表示する。操作はボタン＋セレクト。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:10:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:14:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:18:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:19:0)

// UNIMPLEMENTED: import core.game.hanabi.hanabi (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:20:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:21:0)

const GAME_ID: &str = "hanabi";

const RECRUIT_SECONDS: i64 = 60;

const TURN_SECONDS: i64 = 180;

const MIN_PLAYERS: i64 = 2;

const MAX_PLAYERS: i64 = 5;

const TILE_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("赤", (229, 115, 115)),
    ("青", (100, 181, 246)),
    ("黄", (255, 213, 79)),
    ("緑", (129, 199, 132)),
    ("白", (236, 239, 241)),
];

fn board_png(game: HanabiGame, names: HashMap<i64, String>) -> Vec<u8> {
    let mut rows = vec![COLORS
        .iter()
        .map(|c| {
            (
                if game.piles[(*c) as usize] {
                    (game.piles[(*c) as usize].to_string())
                } else {
                    "―"
                },
                TILE_COLORS
                    .iter()
                    .find(|(k, _)| *k == *c)
                    .map(|(_, v)| *v)
                    .unwrap(),
            )
        })
        .collect()];
    for uid in game.players {
        rows.push(
            game.hands[(uid) as usize]
                .iter()
                .map(|(color, num)| {
                    (
                        (num.to_string()),
                        TILE_COLORS
                            .iter()
                            .find(|(k, _)| *k == color)
                            .map(|(_, v)| *v)
                            .unwrap(),
                    )
                })
                .collect(),
        );
    }
    render_tiles(rows)
}

fn board_text(game: HanabiGame) -> String {
    let mut piles = COLORS
        .iter()
        .map(|c| {
            format!(
                "{}{}",
                COLOR_EMOJI[(*c) as usize],
                game.piles[(*c) as usize] || "―"
            )
        })
        .collect()
        .join(" ");
    let mut discards = game
        .discards
        .iter()
        .map(|(c, n)| format!("{}{}", COLOR_EMOJI[(c) as usize], n))
        .collect()
        .join(" ")
        || "なし";
    format!(
        "場: {}（スコア {}/25）
ヒント ⭐×{}／導火線 💥残り{}／山札 {}枚
捨て札: {}
手番: <@{}> ／ 手札の並びは画像の2行目以降が参加順です",
        piles,
        game.score,
        game.hints,
        game.fuse,
        (game.deck.len() as i64),
        discards,
        game.current
    )
}

// UNIMPLEMENTED: class ActionSelectView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:51:0)

// UNIMPLEMENTED: class HintView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:76:0)

// UNIMPLEMENTED: class Hanabi: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:116:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/hanabi/cog.py:306:0)
}
