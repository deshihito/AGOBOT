//! グローバルチャットの荒らし対策（NG ワード・連投制限・サーバーごとのブロック）。
//!
//! 設定は core.support.guild_settings（bot_kv の namespace "guild_settings"）の "globalchat" セクションに保存する:
//!     {"ng_words": [...], "blocked_users": [user_id, ...], "blocked_guilds": [guild_id, ...]}
//! /setup のグローバルチャットの画面から編集する。新しい SQL は使わない。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:7:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:9:0)

// UNIMPLEMENTED: import unicodedata (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:10:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:12:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:14:0)

const SECTION: &str = "globalchat";

const MAX_WORDS: i64 = 100;

const MAX_BLOCKS: i64 = 100;

const DEFAULT_NG_WORDS: (&str, &str, &str, &str, &str, &str, &str, &str, &str) = (
    "死ね",
    "殺す",
    "消えろ",
    "ちんこ",
    "まんこ",
    "fuck",
    "nigger",
    "discord.gg/",
    "discord.com/invite/",
);

fn normalize(text: String) -> String {
    "NFKC → 小文字 → カタカナをひらがなに。空白は取り除く（\"し ね\" 対策）。";
    text = unicodedata::normalize("NFKC", text || "").lower();
    let mut out = vec![];
    for ch in text {
        let mut code = ord(ch);
        if 12449 <= code && code <= 12534 {
            ch = chr(code - 96);
        }
        if !ch.isspace() {
            out.push(ch);
        }
    }
    out.join("")
}

// UNIMPLEMENTED: function find_ng_word: parameter `words` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:40:0)

fn parse_words(text: String) -> Vec<String> {
    "改行・カンマ区切りの入力を NG ワードの一覧にする（重複は除く）。";
    (seen, result) = (set(), vec![]);
    for part in text || "".replace("、", ",").replace("\n", ",").split(",") {
        part = part.strip();
        if part && !seen.contains(&normalize(part)) {
            seen.add(normalize(part));
            result.push(part[unimplemented!()]);
        }
    }
    result[unimplemented!()]
}

fn parse_ids(text: String) -> Vec<i64> {
    "改行・カンマ・空白区切りの ID 一覧。数字でないものは無視する。";
    let mut result = vec![];
    for part in text || "".replace(",", " ").replace("、", " ").split() {
        part = part.strip("<@!&>#");
        if part.isdigit() && !result.contains(&(part as i64)) {
            result.push((part as i64));
        }
    }
    result[unimplemented!()]
}

fn _int_list(value: Any) -> Vec<i64> {
    if isinstance(value, list) {
        value
            .iter()
            .filter(|v| isinstance(**v, int))
            .map(|v| *v)
            .collect()
    } else {
        vec![]
    }
}

// UNIMPLEMENTED: function settings: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:75:0)

// UNIMPLEMENTED: function is_blocked_by: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:90:0)

// UNIMPLEMENTED: class RateLimiter: field `clock` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:96:0)

fn main() {
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/globalchat/globalchat_moderation.py:85:0)
}
