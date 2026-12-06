//! お題しりとり: お題に合う言葉だけでしりとりをつなぐ、チャンネルで遊ぶ短いパーティーゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「お題しりとり」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 状態はチャンネルごとに ``self.games[channel_id]`` に持ち、終わったら必ず消す。
//! - 勝利数は core/game/hub/party_ranking.py 経由で Supabase の party_game_record_win に送る
//!   （関数が無いときはメモリだけで数える）。
//!
//! 判定のしくみ（純粋関数は Discord に依存しないので単体テストできる）:
//! - 答えはひらがな・カタカナだけ（漢字は読みが決められないため受け付けない）。
//! - ``normalize``: カタカナ→ひらがな、小書き文字→大きい文字（ゃ→や、っ→つ）、
//!   長音「ー」→直前の文字の母音（「らーめん」→「らあめん」）。
//! - しりとりのつながりは濁点・半濁点をゆるく見る（「か」「が」は同じ扱い）。
//!   末尾の「ー」は母音にしてから比べる（「すきー」の次は「い」から）。
//! - 脱落: 「ん」で終わる／同じ言葉をもう一度言う／制限時間切れ／お題に合わないと投票で判定される。
//! - お題の判定: 答えのあと、ほかの生存者が「OK」「NG」ボタンで投票（10秒）。
//!   NG が OK より多いときだけ脱落。同数・無投票はセーフ。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:19:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:20:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:21:0)

// UNIMPLEMENTED: import unicodedata (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:22:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:24:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:25:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:26:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:27:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:28:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:30:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:31:0)

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 60;

const TURN_SECONDS: i64 = 20;

const VOTE_SECONDS: i64 = 10;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 8;

const TOPICS: &[(&str, &[&str])] = &[
    ("食べ物", &["りんご", "すし"]),
    ("動物", &["ねこ", "いぬ"]),
    ("国・都市", &["いたりあ", "ぱり"]),
    ("スポーツ", &["さっかー", "てにす"]),
    ("乗り物", &["くるま", "でんしゃ"]),
    ("職業", &["いしゃ", "けいさつ"]),
    ("植物", &["さくら", "ひまわり"]),
    ("学校にあるもの", &["ちょーく", "つくえ"]),
    ("家にあるもの", &["てれび", "れいぞうこ"]),
    ("色", &["あか", "みどり"]),
];

fn to_hiragana(text: String) -> String {
    text.iter()
        .map(|c| {
            if "ァ" <= *c && *c <= "ヶ" {
                chr(ord(*c) - 96)
            } else {
                *c
            }
        })
        .collect()
        .join("")
}

fn is_kana_word(text: String) -> bool {
    "ひらがな・カタカナ（と「ー」）だけでできた 2 文字以上の言葉か。";
    let mut t = to_hiragana(text || "".strip());
    (t.len() as i64) >= 2 && t.iter().all(|c| "ぁ" <= *c && *c <= "ゖ" || *c == "ー")
}

fn normalize(text: String) -> String {
    "カタカナ→ひらがな、小書き→大きい文字、「ー」→直前の母音。";
    let mut out = vec![];
    for c in to_hiragana(text || "".strip()).translate(SMALL) {
        if c == "ー" {
            if !out.is_empty() && VOWELS.contains(&out[(-1) as usize]) {
                out.push(VOWELS[(out[(-1) as usize]) as usize]);
            } else if !out.is_empty() {
                out.push(out[(-1) as usize]);
            }
            continue;
        }
        out.push(c);
    }
    out.join("")
}

fn loose(c: String) -> String {
    "濁点・半濁点を外す（が→か、ぱ→は）。";
    unicodedata::normalize(
        "NFC",
        unicodedata::normalize("NFD", c)
            .iter()
            .filter(|ch| !("゙", "゚").contains(&**ch))
            .map(|ch| *ch)
            .collect()
            .join(""),
    )
}

fn first_kana(word: String) -> String {
    loose(normalize(word)[unimplemented!()])
}

fn last_kana(word: String) -> String {
    loose(normalize(word)[unimplemented!()])
}

// UNIMPLEMENTED: function check_answer: parameter `prev` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:102:0)

// UNIMPLEMENTED: class ShiritoriGame: field `phase` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:119:0)

fn topic_verdict(ok_votes: i64, ng_votes: i64) -> bool {
    "お題に合っているか。NG が OK より多いときだけ False（同数・無投票はセーフ）。";
    ng_votes <= ok_votes
}

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:171:0)

// UNIMPLEMENTED: class VoteView: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:191:0)

// UNIMPLEMENTED: class OdaiShiritori: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:225:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut SMALL = str.maketrans("ぁぃぅぇぉっゃゅょゎゕゖ", "あいうえおつやゆよわかけ");
    let mut VOWELS = HashMap::new();
    for (_vowel, _row) in (
        ("あ", "あかさたなはまやらわがざだばぱ"),
        ("い", "いきしちにひみりぎじぢびぴ"),
        ("う", "うくすつぬふむゆるぐずづぶぷゔ"),
        ("え", "えけせてねへめれげぜでべぺ"),
        ("お", "おこそとのほもよろをごぞどぼぽ"),
    ) {
        for _c in _row {
            VOWELS[_c] = _vowel;
        }
    }
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/shiritori/cog.py:445:0)
}
