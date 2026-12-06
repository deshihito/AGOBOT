//! Wordle（英語版）: 5 文字の英単語を 6 回以内で当てる。
//!
//! - スラッシュコマンドは増やさず、/game の「Wordle」から始める（GameHub が start_recruit を呼ぶ）。
//! - モード: "shared"（みんなで）＝チャンネルのだれでも推理でき、6 回はみんなで共有。当てた人の勝ち。
//!           "solo"（ひとりで）＝始めた人だけが推理できる。
//! - 推理は盤面の「推理する」ボタン → モーダルに 5 文字を入力。単語リストに無い言葉は回数に数えない。
//! - 判定: <:g_:1563559471048032376> 位置も文字も合う／<:y_:1563559481768411257> 文字はあるが位置が違う／<:b_:1563559473422016512> 無い。
//!   同じ文字が複数あるときは、まず <:g_:1563559471048032376> を確定させ、残りの数だけ左から <:y_:1563559481768411257> にする（本家と同じ）。
//! - 単語リストは Assets/wordle/answers.txt（答え）と allowed.txt（答え以外に推理で使える言葉）。
//! - 勝利数は core/game/hub/party_ranking.py に記録する。手番の時間切れは無いので、放置対策（autoplay）はつながない。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:13:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:14:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:15:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:16:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:17:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:19:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:20:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:22:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:23:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:24:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:25:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:27:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:28:0)

const GAME_ID: &str = "wordle";

const COLOR: i64 = 16777215;

const WORD_LEN: i64 = 5;

const MAX_GUESSES: i64 = 6;

const GAME_SECONDS: i64 = 600;

const MODES: ((&str, &str), &[&str]) = (
    ("shared", "みんなで（チャンネルの全員で推理）"),
    &["solo", "ひとりで（始めた人だけ）"],
);

// UNIMPLEMENTED: function _load: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:44:0)

// UNIMPLEMENTED: function daily_key: parameter `now` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:54:0)

fn daily_answer(key: String) -> String {
    "日付シードで決まる、その日の全員共通の答え。";
    key = key || daily_key();
    let mut seed = (key.replace("-", "") as i64);
    random::Random(seed).choice(ANSWERS)
}

// UNIMPLEMENTED: function score: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:66:0)

// UNIMPLEMENTED: function check_guess: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:83:0)

// UNIMPLEMENTED: class WordleGame: field `host` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:93:0)

// UNIMPLEMENTED: class GuessModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:147:0)

// UNIMPLEMENTED: class BoardView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:158:0)

// UNIMPLEMENTED: class Wordle: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:187:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register(GAME_ID);
    let mut DATA_DIR = asset_path("wordle");
    (GREEN, YELLOW, GRAY) = (G_, Y_, B_);
    let mut ANSWERS = _load("answers.txt".to_string());
    let mut VALID = set(ANSWERS) | set(_load("allowed.txt".to_string()));
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/wordle/cog.py:388:0)
}
