//! 「爆弾処理班」（Bomb Busters 系の協力推理ゲーム）。
//!
//! 盤面表現: ラウンド5では「位置＋公開メモの列挙が本質」として V2 構造化
//! テキストを選んだが、実プレイで「画像がないと何もわからん」と判定された
//! ため方針転換（レビュー対応 2026-11-06）: 共有の進行表示は PIL 盤面画像
//! （core/game/board_image.render_wirecut_board）にし、各ラックを位置番号
//! つきスロットで描く。未カットタイルの数字そのものは画像にも共有テキスト
//! にも出さず、公開済み情報（偶奇ヒント・≠メモ）だけをタイル上に併記する。
//! 自分のタイルは ephemeral でのみ表示する。
//! 操作は対象セレクト（ephemeral）→モーダルで位置と数字を入力する分離方式で、
//! ラックが長くてもセレクト上限に触れない。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:14:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:15:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:16:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:18:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:19:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:21:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:23:0)

// UNIMPLEMENTED: import core.game.wirecut.wirecut (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:24:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:25:0)

const GAME_ID: &str = "wirecut";

const RECRUIT_SECONDS: i64 = 60;

const MIN_PLAYERS: i64 = 2;

const MAX_PLAYERS: i64 = 5;

fn player_labels(game: WireCutGame) -> HashMap<i64, String> {
    unimplemented!()
}

// UNIMPLEMENTED: function board_slots: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:39:0)

fn board_png(game: WireCutGame) -> Vec<u8> {
    let mut labels = player_labels(game);
    let mut players = game
        .players
        .iter()
        .map(|uid| {
            HashMap::from([
                (
                    "label",
                    format!(
                        "{}（情報トークン {}）",
                        labels[(*uid) as usize],
                        game.info_left[(*uid) as usize]
                    ),
                ),
                ("slots", board_slots(game, *uid)),
            ])
        })
        .collect();
    let mut fuse_left = game.max_miss - game.misses;
    let mut key = (
        "wirecut",
        tuple(
            players
                .iter()
                .map(|p| (*p["label"], tuple(*p["slots"])))
                .collect(),
        ),
        game.remaining_numbers(),
        fuse_left,
        game.max_miss,
    );
    render_cached(key, || render_wirecut_board(players))
}

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:68:0)

fn status_text(game: WireCutGame) -> String {
    let mut labels = player_labels(game);
    let mut lines = vec![format!(
        "残り数字ワイヤー: **{}本**／ヒューズ: **{}/{}**",
        game.remaining_numbers(),
        game.max_miss - game.misses,
        game.max_miss
    )];
    for uid in game.players {
        let mut cut_count = (0..(game.rack(uid).len() as i64))
            .iter()
            .filter(|i| game.is_cut(uid, **i))
            .count() as i64;
        lines.push(format!(
            "{} <@{}>（情報 {}／カット済み {}枚）",
            labels[(uid) as usize],
            uid,
            game.info_left[(uid) as usize],
            cut_count
        ));
    }
    lines.push(
        "各タイルの状態は盤面画像を見てください（数字は左から小さい順、赤の位置だけ不明）。"
            .to_string(),
    );
    if !game.finished {
        lines.push(format!(
            "
手番は {} <@{}> です。",
            labels[(game.current) as usize],
            game.current
        ));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class DeclareModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:84:0)

// UNIMPLEMENTED: class InfoModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:99:0)

// UNIMPLEMENTED: class TargetView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:112:0)

// UNIMPLEMENTED: class WireCut: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:151:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wirecut/cog.py:339:0)
}
