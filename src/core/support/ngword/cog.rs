//! NGワード: 自分だけ知らない「NGワード」を言ったら脱落する、チャンネルで遊ぶ短いパーティーゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「NGワード」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 状態はチャンネルごとに ``self.games[channel_id]`` に持ち、終わったら必ず消す。
//! - 勝利数は core/game/hub/party_ranking.py 経由で Supabase の party_game_record_win に送る。
//!   関数がまだ無いときはメモリだけで数える（Bot を再起動すると消える）。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:9:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:10:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:12:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:13:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:14:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:15:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:16:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:18:0)

const COLOR: i64 = 16777215;

const RECRUIT_SECONDS: i64 = 60;

const GAME_SECONDS: i64 = 180;

const MIN_PLAYERS: i64 = 3;

const MAX_PLAYERS: i64 = 8;

const NG_WORDS: &[&str] = &[
    "うん",
    "ええ",
    "なるほど",
    "たしかに",
    "すごい",
    "やばい",
    "えっ",
    "まじ",
    "ほんと",
    "いいね",
    "わかる",
    "ありがとう",
    "ごめん",
    "おはよう",
    "おつかれ",
    "わたし",
    "ぼく",
    "なんで",
    "どう",
    "それ",
    "これ",
    "あれ",
    "ちょっと",
    "めっちゃ",
    "かわいい",
    "おいしい",
    "たのしい",
    "ねむい",
    "ゲーム",
    "今日",
    "明日",
    "好き",
    "笑",
    "w",
    "草",
    "はい",
    "いや",
    "でも",
    "だから",
    "とりあえず",
];

const TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

const DEFAULT_MINUTES: i64 = 3;

const MODES: &[(&str, &str)] = &[("word", "ワードモード"), ("char", "一文字モード")];

fn normalize_kana(text: String) -> String {
    "カタカナ→ひらがな、小書き文字→大きい文字（ゃ→や、ッ→つ）。濁点は残す（「か」と「が」は別の文字）。";
    let mut out = text
        || ""
            .iter()
            .map(|c| {
                if "ァ" <= *c && *c <= "ヶ" {
                    chr(ord(*c) - 96)
                } else {
                    *c
                }
            })
            .collect()
            .join("");
    out.translate(_SMALL)
}

fn contains_ng_char(text: String, char: String) -> bool {
    "一文字モード: 正規化したメッセージに NG 文字が含まれるか。";
    normalize_kana(text).contains(normalize_kana(char))
}

fn contains_ng(text: String, word: String) -> bool {
    "大文字小文字を区別せずに、メッセージに NG ワードが含まれるか。";
    text || "".lower().contains(&word.to_lowercase())
}

// UNIMPLEMENTED: class NGGame: field `minutes` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:63:0)

// UNIMPLEMENTED: class PlayPanel: inheritance from GamePanelView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:91:0)

// UNIMPLEMENTED: class NGWord: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:118:0)

fn main() {
    let mut NG_CHARS = list("あうえおきくけこさすせそちつなねひふほまみむめもやゆよらりれろわ");
    let mut _SMALL = str.maketrans("ぁぃぅぇぉっゃゅょゎゕゖ", "あいうえおつやゆよわかけ");
    let mut PlayView = PlayPanel;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/ngword/cog.py:227:0)
}
