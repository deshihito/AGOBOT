//! 「めんどうパス」（Cockroach Poker 系の押し付け合いブラフゲーム）。
//!
//! AGO読み替え: 害虫カードを「めんどうな用事」カード（宿題・残業など）に変更。
//! 盤面表現: 状態は「各人の手札枚数・場のカード・いま回っている宣言」だけで
//! 空間性がないため V2 構造化テキスト（判断は実装ログ参照）。手札と回ってきた
//! カードの中身は ephemeral でのみ表示する。
//! 進行はセッションメッセージ1通を編集し続ける方式（レビュー対応 2026-11-06:
//! 判定結果もパネル内の「直近の判定」に集約し、ゲーム中の新規投稿はしない）。
//! 配布は1人5枚に絞って短縮した（山の残りは使わない）。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:12:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:13:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:19:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:20:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:21:0)

// UNIMPLEMENTED: import core.game.mendou.mendou (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:22:0)

const GAME_ID: &str = "mendou";

const RECRUIT_SECONDS: i64 = 60;

const MIN_PLAYERS: i64 = 2;

const MAX_PLAYERS: i64 = 6;

fn labels(game: MendouGame) -> HashMap<i64, String> {
    unimplemented!()
}

fn status_text(game: MendouGame) -> String {
    let mut names = labels(game);
    let mut lines = vec![];
    for uid in game.players {
        let mut front_total = sum(game.fronts[(uid) as usize].values());
        lines.push(format!(
            "{} <@{}>: 手札{}枚／場{}枚",
            names[(uid) as usize],
            uid,
            game.hand_size(uid),
            front_total
        ));
    }
    if game.last_result != () {
        let mut r = game.last_result;
        let mut truth_text = if r["truth"] { "本当" } else { "嘘" };
        let mut guess_text = if r["guessed_right"] {
            "見抜きました！"
        } else {
            "騙されました…"
        };
        lines.push(format!(
            "
直近の判定: カードは『{}』、宣言は{}でした。{}{} <@{}> が引き取りました。",
            r["card"],
            truth_text,
            guess_text,
            names[(r["taker"]) as usize],
            r["taker"]
        ));
    }
    if game.chain_active {
        lines.push(format!(
            "
{} <@{}> が {} <@{}> に「これは『{}』だ」と言ってカードを渡しました。",
            names[(game.passer) as usize],
            game.passer,
            names[(game.holder) as usize],
            game.holder,
            game.declaration
        ));
    } else if !game.finished {
        lines.push(format!(
            "
次にカードを渡すのは {} <@{}> です。",
            names[(game.starter) as usize],
            game.starter
        ));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class PassView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:59:0)

fn fronts_png(game: MendouGame) -> Option<Vec<u8>> {
    "各プレイヤーの場のカード（公開情報のみ）のタイル画像。場が空なら None。";
    let mut names = labels(game);
    let mut rows = vec![];
    for uid in game.players {
        let mut kinds = game.fronts[(uid) as usize]
            .items()
            .iter()
            .filter(|(k, n)| n > 0)
            .map(|(k, n)| (k, n))
            .collect();
        if kinds {
            rows.push((format!("{} の場", names[(uid) as usize]), kinds));
        }
    }
    if rows.is_empty() {
        return None;
    }
    let mut key = (
        "mendou-fronts",
        tuple(
            rows.iter()
                .map(|(label, kinds)| (label, tuple(kinds)))
                .collect(),
        ),
    );
    Some(render_cached(key, || render_mendou_rows(rows)))
}

fn hand_png(game: MendouGame, uid: i64) -> Vec<u8> {
    "自分の手札のタイル画像（ephemeral 専用）。";
    let mut kinds = game.hands[(uid) as usize]
        .items()
        .iter()
        .filter(|(k, n)| n > 0)
        .map(|(k, n)| (k, n))
        .collect();
    let mut key = ("mendou-hand", tuple(kinds));
    render_cached(key, || render_mendou_rows(vec![("あなたの手札", kinds)]))
}

// UNIMPLEMENTED: class Mendou: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:144:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("mendou");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/mendou/cog.py:332:0)
}
