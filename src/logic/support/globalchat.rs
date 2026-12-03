//! グローバルチャットの荒らし対策（NG ワード・連投制限・ブロック判定）。
//! 元: core/support/globalchat/globalchat_moderation.py
//!
//! 設定の保存（bot_kv の "globalchat" セクション読み書き）は対象外で、
//! ここでは生の設定値の掃除、NG ワード検出、入力パース、ブロック判定、
//! 連投制限の状態機械を移植する。
//!
//! Python 版との差分:
//! - RateLimiter の時計は呼び出し側が単調時刻（秒）を渡す形にした
//!   （Python 版は time.monotonic を内部で読む）。
//! - parse_ids の数字判定は ASCII 数字＋全角数字のみ受ける
//!   （Python の str.isdigit + int() は他の Unicode 数字も受ける）。

use std::collections::{HashMap, HashSet, VecDeque};

use unicode_normalization::UnicodeNormalization;

pub const SECTION: &str = "globalchat";
pub const MAX_WORDS: usize = 100;
pub const MAX_BLOCKS: usize = 100;

/// どのサーバーでも転送しない既定の NG ワード（正規化後の形で比較する）。
pub const DEFAULT_NG_WORDS: [&str; 9] = [
    "死ね",
    "殺す",
    "消えろ",
    "ちんこ",
    "まんこ",
    "fuck",
    "nigger",
    "discord.gg/",
    "discord.com/invite/",
];

/// NFKC → 小文字 → カタカナをひらがなに。空白は取り除く（"し ね" 対策）。
pub fn normalize(text: &str) -> String {
    let lowered: String = text.nfkc().collect::<String>().to_lowercase();
    let mut out = String::new();
    for ch in lowered.chars() {
        let ch = if (0x30A1..=0x30F6).contains(&(ch as u32)) {
            char::from_u32(ch as u32 - 0x60).unwrap_or(ch)
        } else {
            ch
        };
        if !ch.is_whitespace() {
            out.push(ch);
        }
    }
    out
}

/// 最初に見つかった NG ワード（元の表記）を返す。なければ None。
pub fn find_ng_word<'a>(text: &str, words: &[&'a str]) -> Option<&'a str> {
    let body = normalize(text);
    for word in words {
        let w = normalize(word);
        if !w.is_empty() && body.contains(&w) {
            return Some(word);
        }
    }
    None
}

/// 改行・カンマ区切りの入力を NG ワードの一覧にする（重複は除く）。
pub fn parse_words(text: &str) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut result: Vec<String> = Vec::new();
    let unified = text.replace(['、', '\n'], ",");
    for part in unified.split(',') {
        let part = part.trim();
        if !part.is_empty() && seen.insert(normalize(part)) {
            result.push(part.chars().take(50).collect());
        }
    }
    result.into_iter().take(MAX_WORDS).collect()
}

/// 10進数字として解釈できる文字か（ASCII＋全角）。
fn digit_value(c: char) -> Option<i64> {
    if c.is_ascii_digit() {
        Some(c as i64 - '0' as i64)
    } else if ('０'..='９').contains(&c) {
        Some(c as i64 - '０' as i64)
    } else {
        None
    }
}

/// 改行・カンマ・空白区切りの ID 一覧。数字でないものは無視する。
pub fn parse_ids(text: &str) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    let unified = text.replace([',', '、'], " ");
    for part in unified.split_whitespace() {
        let part = part.trim_matches(|c| matches!(c, '<' | '@' | '!' | '&' | '>' | '#'));
        if part.is_empty() || !part.chars().all(|c| digit_value(c).is_some()) {
            continue;
        }
        let mut value: i64 = 0;
        for c in part.chars() {
            value = value
                .saturating_mul(10)
                .saturating_add(digit_value(c).unwrap());
        }
        if !result.contains(&value) {
            result.push(value);
        }
    }
    result.into_iter().take(MAX_BLOCKS).collect()
}

/// 生の設定値の要素（JSON の値の型再現）。
#[derive(Debug, Clone, PartialEq)]
pub enum RawScalar {
    Int(i64),
    Bool(bool),
    Str(String),
    Other,
}

/// Python 版 _int_list: リスト中の int だけを残す
/// （Python では bool も int 扱いなので True は 1 として残る）。
pub fn int_list(value: &[RawScalar]) -> Vec<i64> {
    value
        .iter()
        .filter_map(|v| match v {
            RawScalar::Int(n) => Some(*n),
            RawScalar::Bool(b) => Some(*b as i64),
            _ => None,
        })
        .collect()
}

/// グローバルチャット設定（掃除済み）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlobalChatSettings {
    pub ng_words: Vec<String>,
    pub blocked_users: Vec<i64>,
    pub blocked_guilds: Vec<i64>,
}

impl GlobalChatSettings {
    /// 生の設定値から掃除する（文字列でないワード、int でない ID は落とす）。
    pub fn from_raw(
        ng_words: &[RawScalar],
        blocked_users: &[RawScalar],
        blocked_guilds: &[RawScalar],
    ) -> Self {
        GlobalChatSettings {
            ng_words: ng_words
                .iter()
                .filter_map(|v| match v {
                    RawScalar::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            blocked_users: int_list(blocked_users),
            blocked_guilds: int_list(blocked_guilds),
        }
    }
}

/// 転送先のサーバーが、この送信者または送信元サーバーをブロックしているか。
pub fn is_blocked_by(settings: &GlobalChatSettings, user_id: i64, source_guild_id: i64) -> bool {
    settings.blocked_users.contains(&user_id) || settings.blocked_guilds.contains(&source_guild_id)
}

/// ユーザーごと（サーバーをまたいで）の連投制限。
///
/// window 秒の間に limit 件まで。超えたら cooldown 秒のあいだ転送しない。
/// クールダウン中にさらに送ると、クールダウンが延びる（最大 max_cooldown 秒）。
pub struct RateLimiter {
    pub limit: usize,
    pub window: f64,
    pub cooldown: f64,
    pub max_cooldown: f64,
    hits: HashMap<i64, VecDeque<f64>>,
    until: HashMap<i64, f64>,
    strikes: HashMap<i64, i64>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(5, 10.0, 30.0, 300.0)
    }
}

impl RateLimiter {
    pub fn new(limit: usize, window: f64, cooldown: f64, max_cooldown: f64) -> Self {
        RateLimiter {
            limit,
            window,
            cooldown,
            max_cooldown,
            hits: HashMap::new(),
            until: HashMap::new(),
            strikes: HashMap::new(),
        }
    }

    /// (転送してよいか, 残りクールダウン秒, 今回初めて制限にかかったか) を返す。
    /// `now` は単調時刻（秒）。
    pub fn check(&mut self, user_id: i64, now: f64) -> (bool, f64, bool) {
        let until = *self.until.get(&user_id).unwrap_or(&0.0);
        if now < until {
            // 送り続けている: クールダウンを延ばす
            let extended = (until + self.cooldown / 2.0).min(now + self.max_cooldown);
            self.until.insert(user_id, extended);
            return (false, extended - now, false);
        }
        let hits = self.hits.entry(user_id).or_default();
        while let Some(&front) = hits.front() {
            if now - front > self.window {
                hits.pop_front();
            } else {
                break;
            }
        }
        if hits.len() >= self.limit {
            let strikes = self.strikes.entry(user_id).or_insert(0);
            *strikes += 1;
            let length = (self.cooldown * *strikes as f64).min(self.max_cooldown);
            self.until.insert(user_id, now + length);
            hits.clear();
            return (false, length, true);
        }
        if hits.is_empty() && now - until > self.max_cooldown {
            self.strikes.remove(&user_id); // しばらくおとなしければ段階を戻す
        }
        hits.push_back(now);
        (true, 0.0, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 以下、期待値は Python 原本を実行して取得したオラクル。
    #[test]
    fn normalize_oracle() {
        assert_eq!(normalize("シネ！"), "しね!");
        assert_eq!(normalize("ＦＵＣＫ"), "fuck");
        assert_eq!(normalize("し ね"), "しね");
        assert_eq!(normalize("Discord.GG/abc"), "discord.gg/abc");
        assert_eq!(normalize("カタカナ"), "かたかな");
        assert_eq!(normalize("ＡＢＣ　１２３"), "abc123");
        assert_eq!(normalize(""), "");
    }

    #[test]
    fn find_ng_word_oracle() {
        let defaults: Vec<&str> = DEFAULT_NG_WORDS.to_vec();
        assert_eq!(find_ng_word("シネ", &defaults), None);
        assert_eq!(find_ng_word("こんにちは", &defaults), None);
        assert_eq!(
            find_ng_word("join discord.gg/xyz now", &defaults),
            Some("discord.gg/")
        );
        // 正規化して一致するものは拾う（漢字の「死ね」は読みに化けないので
        // 「シネ」では一致しない、という原本の挙動もそのまま）
        assert_eq!(find_ng_word("死ね", &defaults), Some("死ね"));
        assert_eq!(find_ng_word("ＦＵＣＫ", &defaults), Some("fuck"));
        // 空ワードは無視する
        assert_eq!(find_ng_word("abc", &["", "ab"]), Some("ab"));
    }

    #[test]
    fn parse_oracle() {
        assert_eq!(
            parse_words("死ね、殺す\n死ね, カスタム ,"),
            vec!["死ね", "殺す", "カスタム"]
        );
        let long = parse_words(&"あ".repeat(60));
        assert_eq!(long, vec!["あ".repeat(50)]);
        assert_eq!(
            parse_ids("<@123>, 456 <#789> abc 123 <@!42>"),
            vec![123, 456, 789, 42]
        );
        assert_eq!(parse_ids(""), Vec::<i64>::new());
        assert_eq!(
            int_list(&[
                RawScalar::Int(1),
                RawScalar::Bool(true),
                RawScalar::Str("3".into()),
                RawScalar::Other,
                RawScalar::Int(7),
            ]),
            vec![1, 1, 7]
        );
    }

    #[test]
    fn parse_words_caps_at_max() {
        let input: Vec<String> = (0..150).map(|i| format!("w{i}")).collect();
        let parsed = parse_words(&input.join(","));
        assert_eq!(parsed.len(), MAX_WORDS);
    }

    #[test]
    fn blocked_judgement() {
        let s = GlobalChatSettings::from_raw(
            &[RawScalar::Str("死ね".into()), RawScalar::Int(3)],
            &[RawScalar::Int(111)],
            &[RawScalar::Int(222), RawScalar::Bool(false)],
        );
        assert_eq!(s.ng_words, vec!["死ね"]);
        assert_eq!(s.blocked_guilds, vec![222, 0]);
        assert!(is_blocked_by(&s, 111, 999));
        assert!(is_blocked_by(&s, 999, 222));
        assert!(!is_blocked_by(&s, 999, 888));
    }

    // Python 原本の RateLimiter にフェイク時計を入れて実行したオラクル列。
    #[test]
    fn rate_limiter_oracle() {
        let mut rl = RateLimiter::new(3, 10.0, 30.0, 90.0);
        let times = [
            1000.0, 1001.0, 1002.0, 1003.0, 1004.0, 1010.0, 1100.0, 1101.0, 1102.0, 1103.0, 1200.0,
            1201.0, 1202.0, 1203.0, 1204.0,
        ];
        let expected: [(bool, f64, bool); 15] = [
            (true, 0.0, false),
            (true, 0.0, false),
            (true, 0.0, false),
            (false, 30.0, true),
            (false, 44.0, false),
            (false, 53.0, false),
            (true, 0.0, false),
            (true, 0.0, false),
            (true, 0.0, false),
            (false, 60.0, true),
            (true, 0.0, false),
            (true, 0.0, false),
            (true, 0.0, false),
            (false, 90.0, true),
            (false, 90.0, false),
        ];
        for (t, exp) in times.iter().zip(expected.iter()) {
            assert_eq!(&rl.check(1, *t), exp, "at t={t}");
        }
    }

    #[test]
    fn rate_limiter_users_are_independent() {
        let mut rl = RateLimiter::new(1, 10.0, 30.0, 300.0);
        assert_eq!(rl.check(1, 0.0), (true, 0.0, false));
        assert_eq!(rl.check(2, 0.0), (true, 0.0, false));
        assert_eq!(rl.check(1, 1.0), (false, 30.0, true));
        assert_eq!(rl.check(2, 1.0), (false, 30.0, true));
    }
}
