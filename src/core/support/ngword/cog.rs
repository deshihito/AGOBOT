//! NGワード: 自分だけ知らない「NGワード」を言ったら脱落する、チャンネルで遊ぶ短いパーティーゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「NGワード」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 状態はチャンネルごとに ``self.games[channel_id]`` に持ち、終わったら必ず消す。
//! - 勝利数は core/game/hub/party_ranking.py 経由で Supabase の party_game_record_win に送る。
//!   関数がまだ無いときはメモリだけで数える（Bot を再起動すると消える）。

// import asyncio (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/ngword/cog.py:12:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/support/ngword/cog.py:14:0)

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/ngword/cog.py:16:0)

// project import `core.game.hub` resolved via crate::

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 60;

pub const GAME_SECONDS: i64 = 180;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 8;

pub const NG_WORDS: &[&str] = &[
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

pub const TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

pub const DEFAULT_MINUTES: i64 = 3;

pub const MODES: &[(&str, &str)] = &[("word", "ワードモード"), ("char", "一文字モード")];

pub fn normalize_kana(text: String) -> String {
    let mut out = {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .into_iter()
    .map(|c| {
        if {
            let __cmp_0 = c;
            ("ァ" <= __cmp_0) && (__cmp_0 <= "ヶ")
        } {
            chr(ord(c) - 96)
        } else {
            c
        }
    })
    .join("");
    out.translate(_SMALL)
}

pub fn contains_ng_char(text: String, char: String) -> bool {
    normalize_kana(text).contains(&normalize_kana(char))
}

pub fn contains_ng(text: String, word: String) -> bool {
    {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .lower()
    .contains(&word.to_lowercase())
}

// UNIMPLEMENTED: class NGGame: field `minutes` has no usable type annotation (from the __init__ parameter) (core/support/ngword/cog.py:63:0)

// UNIMPLEMENTED: class PlayPanel: inheritance from GamePanelView is not supported in v1 (core/support/ngword/cog.py:91:0)

// UNIMPLEMENTED: class NGWord: inheritance from commands.Cog is not supported in v1 (core/support/ngword/cog.py:118:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/ngword/cog.py:227:0)

pub fn main() {
    let mut NG_CHARS = "あうえおきくけこさすせそちつなねひふほまみむめもやゆよらりれろわ"
        .chars()
        .map(|__c| __c.to_string())
        .collect::<Vec<_>>();
    let mut _SMALL = str.maketrans("ぁぃぅぇぉっゃゅょゎゕゖ", "あいうえおつやゆよわかけ");
    let mut PlayView = PlayPanel;
}
