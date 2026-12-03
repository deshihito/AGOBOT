//! NGワードゲームの検出ロジックとゲーム状態。
//! 元: core/support/ngword/cog.py
//!
//! 自分だけ知らない「NGワード」を言ったら脱落するパーティーゲーム。
//! ここでは単語/一文字の検出、正規化、配布、脱落判定の純粋ロジックのみを
//! 移植する。募集フロー・パネル表示・勝利数記録（party_ranking）は対象外。
//!
//! Python 版との差分:
//! - 参加者は member オブジェクトの代わりに user_id の列で保持する
//!   （挿入順は Python の dict と同じく保持する）。
//! - `hits` は Python 版が未配布の user_id で KeyError になる箇所を
//!   Rust 版は false に倒す（通常フローでは到達しない）。

use std::collections::HashMap;

use rand::seq::index;
use rand::Rng;

pub const COLOR: u32 = 0xFFFFFF;
pub const RECRUIT_SECONDS: u64 = 60;
/// 既定（3分）。互換のため残す。
pub const GAME_SECONDS: u64 = 180;
pub const MIN_PLAYERS: usize = 3;
pub const MAX_PLAYERS: usize = 8;

pub const NG_WORDS: [&str; 40] = [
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

/// 制限時間の選択肢（分）。
pub const TIME_CHOICES: [i64; 3] = [3, 5, 10];
pub const DEFAULT_MINUTES: i64 = 3;

pub const MODE_WORD: &str = "word";
pub const MODE_CHAR: &str = "char";

/// モードの表示名。未知のモードは None（Python 版は dict 引き）。
pub fn mode_label(mode: &str) -> Option<&'static str> {
    match mode {
        MODE_WORD => Some("ワードモード"),
        MODE_CHAR => Some("一文字モード"),
        _ => None,
    }
}

/// 一文字モードの NG 文字（32文字）。
/// 会話でほぼ毎回出る文字と、ほとんど出ない文字を外した選定は原本どおり。
pub const NG_CHARS: [char; 32] = [
    'あ', 'う', 'え', 'お', 'き', 'く', 'け', 'こ', 'さ', 'す', 'せ', 'そ', 'ち', 'つ', 'な', 'ね',
    'ひ', 'ふ', 'ほ', 'ま', 'み', 'む', 'め', 'も', 'や', 'ゆ', 'よ', 'ら', 'り', 'れ', 'ろ', 'わ',
];

/// 小書き文字→大きい文字の対応（原本の _SMALL）。
fn small_kana_to_large(c: char) -> char {
    match c {
        'ぁ' => 'あ',
        'ぃ' => 'い',
        'ぅ' => 'う',
        'ぇ' => 'え',
        'ぉ' => 'お',
        'っ' => 'つ',
        'ゃ' => 'や',
        'ゅ' => 'ゆ',
        'ょ' => 'よ',
        'ゎ' => 'わ',
        'ゕ' => 'か',
        'ゖ' => 'け',
        _ => c,
    }
}

/// カタカナ→ひらがな、小書き文字→大きい文字（ゃ→や、ッ→つ）。
/// 濁点は残す（「か」と「が」は別の文字）。
pub fn normalize_kana(text: &str) -> String {
    text.chars()
        .map(|c| {
            let converted = if ('ァ'..='ヶ').contains(&c) {
                char::from_u32(c as u32 - 0x60).unwrap_or(c)
            } else {
                c
            };
            small_kana_to_large(converted)
        })
        .collect()
}

/// 一文字モード: 正規化したメッセージに NG 文字が含まれるか。
pub fn contains_ng_char(text: &str, ng_char: char) -> bool {
    let needle = normalize_kana(&ng_char.to_string());
    normalize_kana(text).contains(needle.as_str())
}

/// 大文字小文字を区別せずに、メッセージに NG ワードが含まれるか。
pub fn contains_ng(text: &str, word: &str) -> bool {
    text.to_lowercase().contains(&word.to_lowercase())
}

/// 1チャンネル分のゲーム状態（Python 版 NGGame）。
#[derive(Debug, Clone, PartialEq)]
pub struct NgGame {
    pub minutes: i64,
    pub seconds: i64,
    pub mode: String,
    pub channel_id: i64,
    pub guild_id: i64,
    pub host_id: i64,
    /// 参加者の user_id（挿入順）。
    pub players: Vec<i64>,
    /// user_id -> NG ワード/文字。
    pub words: HashMap<i64, String>,
    /// 脱落した user_id（順番）。
    pub out: Vec<i64>,
    /// recruit / playing / done
    pub phase: String,
}

impl NgGame {
    pub fn new(channel_id: i64, guild_id: i64, host_id: i64, minutes: i64, mode: &str) -> Self {
        let minutes = if TIME_CHOICES.contains(&minutes) {
            minutes
        } else {
            DEFAULT_MINUTES
        };
        let mode = if mode == MODE_WORD || mode == MODE_CHAR {
            mode
        } else {
            MODE_WORD
        };
        NgGame {
            minutes,
            seconds: minutes * 60,
            mode: mode.to_string(),
            channel_id,
            guild_id,
            host_id,
            players: Vec::new(),
            words: HashMap::new(),
            out: Vec::new(),
            phase: "recruit".to_string(),
        }
    }

    /// 生存している参加者の user_id。
    pub fn alive(&self) -> Vec<i64> {
        self.players
            .iter()
            .copied()
            .filter(|uid| !self.out.contains(uid))
            .collect()
    }

    /// その参加者が自分の NG ワード/文字を言ったか。
    pub fn hits(&self, uid: i64, text: &str) -> bool {
        let Some(word) = self.words.get(&uid) else {
            return false;
        };
        if self.mode == MODE_CHAR {
            let mut chars = word.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => contains_ng_char(text, c),
                _ => false,
            }
        } else {
            contains_ng(text, word)
        }
    }

    /// 参加者全員に NG ワード/文字を配る（重複なし）。
    pub fn deal<R: Rng>(&mut self, rng: &mut R) {
        let pool: Vec<String> = if self.mode == MODE_CHAR {
            NG_CHARS.iter().map(|c| c.to_string()).collect()
        } else {
            NG_WORDS.iter().map(|s| s.to_string()).collect()
        };
        let picked = index::sample(rng, pool.len(), self.players.len());
        self.words = self
            .players
            .iter()
            .copied()
            .zip(picked.iter().map(|i| pool[i].clone()))
            .collect();
    }

    /// 発言で脱落させる。脱落させたら true
    /// （Python 版 handle_message の状態変更部分）。
    pub fn apply_message(&mut self, uid: i64, text: &str) -> bool {
        if self.phase != "playing" {
            return false;
        }
        if !self.players.contains(&uid) || self.out.contains(&uid) {
            return false;
        }
        if !self.hits(uid, text) {
            return false;
        }
        self.out.push(uid);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn banks_match_python() {
        assert_eq!(NG_WORDS.len(), 40);
        assert_eq!(NG_WORDS[0], "うん");
        assert_eq!(NG_WORDS[39], "とりあえず");
        assert_eq!(NG_CHARS.len(), 32);
        assert_eq!(mode_label("word"), Some("ワードモード"));
        assert_eq!(mode_label("char"), Some("一文字モード"));
        assert_eq!(mode_label("x"), None);
    }

    // 以下、期待値は Python 原本の関数を実行して取得したオラクル。
    #[test]
    fn normalize_kana_oracle() {
        assert_eq!(normalize_kana("カタカナ"), "かたかな");
        assert_eq!(normalize_kana("ッャュョヮ"), "つやゆよわ");
        assert_eq!(normalize_kana("ガギグ"), "がぎぐ");
        assert_eq!(normalize_kana("ァィゥェォ"), "あいうえお");
        assert_eq!(normalize_kana("ヵヶ"), "かけ");
        assert_eq!(normalize_kana("abcＡＢＣ"), "abcＡＢＣ");
        assert_eq!(normalize_kana("をヰヱ"), "をゐゑ");
        assert_eq!(normalize_kana(""), "");
    }

    #[test]
    fn contains_oracle() {
        assert!(contains_ng_char("カタカナです", 'た'));
        assert!(contains_ng_char("ちょっと", 'つ'));
        assert!(!contains_ng_char("こんにちは", 'た'));
        assert!(contains_ng_char("ゃ", 'や'));
        assert!(contains_ng("Hello World", "world"));
        assert!(contains_ng("こんにちは", "にち"));
        assert!(!contains_ng("abc", "D"));
    }

    #[test]
    fn game_defaults_oracle() {
        let g = NgGame::new(1, 2, 3, 7, "weird");
        assert_eq!((g.minutes, g.seconds, g.mode.as_str()), (3, 180, "word"));
        let g = NgGame::new(1, 2, 3, 5, "char");
        assert_eq!((g.minutes, g.seconds, g.mode.as_str()), (5, 300, "char"));
        let g = NgGame::new(1, 2, 3, DEFAULT_MINUTES, "word");
        assert_eq!(g.phase, "recruit");
    }

    #[test]
    fn deal_assigns_unique_words_and_hits() {
        let mut g = NgGame::new(1, 2, 3, 3, "word");
        g.players = vec![10, 20, 30];
        let mut rng = StdRng::seed_from_u64(1);
        g.deal(&mut rng);
        assert_eq!(g.words.len(), 3);
        let mut ws: Vec<&String> = g.words.values().collect();
        ws.sort();
        ws.dedup();
        assert_eq!(ws.len(), 3);
        // 自分のワードを言えば当たる、他人のワードでは当たらない
        let mine = g.words[&10].clone();
        assert!(g.hits(10, &format!("さっきの{mine}の件")));
        let others = g.words[&20].clone();
        if others != mine {
            assert!(!g.hits(10, &others) || others == mine);
        }
    }

    #[test]
    fn deal_char_mode_and_elimination() {
        let mut g = NgGame::new(1, 2, 3, 3, "char");
        g.players = vec![10, 20, 30];
        let mut rng = StdRng::seed_from_u64(2);
        g.deal(&mut rng);
        for w in g.words.values() {
            assert_eq!(w.chars().count(), 1);
        }
        g.phase = "playing".to_string();
        let c = g.words[&10].clone();
        assert!(g.apply_message(10, &c));
        assert_eq!(g.out, vec![10]);
        assert_eq!(g.alive(), vec![20, 30]);
        // 脱落者・非参加者・フェーズ外は当たらない
        assert!(!g.apply_message(10, &c));
        assert!(!g.apply_message(99, &c));
        g.phase = "done".to_string();
        let c20 = g.words[&20].clone();
        assert!(!g.apply_message(20, &c20));
    }
}
