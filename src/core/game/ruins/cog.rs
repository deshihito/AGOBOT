//! 「アゴ遺跡の秘宝」（Incan Gold 系チキンレース）。
//!
//! 盤面表現: 探検の道（公開されたカードの履歴）はタイルの並びが視覚情報の核
//! なので、PIL タイル画像（core/board_image.render_tiles）で見せる。公開は
//! ステップごとに新しいメッセージで送り、編集時の添付落ちを避ける。
//! 操作は「進む/帰る」の2ボタン同時選択に分離する。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:14:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:18:0)

// UNIMPLEMENTED: import core.game.ruins.ruins (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:19:0)

const GAME_ID: &str = "ruins";

const RECRUIT_SECONDS: i64 = 60;

const DECIDE_SECONDS: i64 = 30;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 8;

const HAZARD_TILE: &[(&str, (&str, &[i64]))] = &[
    ("落石", ("落", &[121, 85, 72])),
    ("毒蛇", ("蛇", &[104, 159, 56])),
    ("大蜘蛛", ("蛛", &[84, 110, 122])),
    ("炎", ("炎", &[229, 115, 115])),
    ("ミイラ", ("ミ", &[161, 136, 127])),
];

fn path_png(game: RuinsGame) -> Vec<u8> {
    let mut tiles = vec![];
    for (kind, value) in game.path {
        if kind == "treasure" {
            tiles.push(((value.to_string()), (0, 150, 136)));
        } else if kind == "artifact" {
            tiles.push(("秘", (255, 193, 7)));
        } else {
            tiles.push(
                HAZARD_TILE
                    .iter()
                    .find(|(k, _)| *k == value)
                    .map(|(_, v)| *v)
                    .unwrap_or(("危", (120, 120, 120))),
            );
        }
    }
    let mut rows = (0..(tiles.len() as i64))
        .step_by(10 as usize)
        .iter()
        .map(|i| tiles[unimplemented!()])
        .collect()
        || vec![vec![("・", (60, 60, 60))]];
    render_tiles(rows)
}

// UNIMPLEMENTED: function event_text: parameter `event` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:49:0)

// UNIMPLEMENTED: class Ruins: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:67:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("ruins");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/ruins/cog.py:189:0)
}
