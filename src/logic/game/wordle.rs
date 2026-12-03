//! Wordle（英語版）の判定ロジック。元: core/game/wordle/cog.py の判定部分
//!
//! 5文字の英単語を6回以内で当てる。判定は本家どおり: まず位置一致（緑）を確定させ、
//! 残りの答え文字の数だけ左から黄にする（重複文字の扱いが要点）。
//! 単語リスト（answers / allowed）の読み込み自体は配線側の責務で、ここには
//! `valid` として渡す。デイリー答えは Python版 `random.Random(seed).choice` と
//! 同じ結果になるよう、CPython の MT19937 シード手順を再現している。

use std::collections::{HashMap, HashSet};

pub const WORD_LEN: usize = 5;
pub const MAX_GUESSES: usize = 6;
pub const GAME_SECONDS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    Green,
    Yellow,
    Gray,
}

impl Mark {
    fn rank(self) -> u8 {
        match self {
            Mark::Gray => 0,
            Mark::Yellow => 1,
            Mark::Green => 2,
        }
    }
}

/// 推理の色を返す（重複文字も本家どおり）。
pub fn score(guess: &str, answer: &str) -> Vec<Mark> {
    let guess: Vec<char> = guess.to_lowercase().chars().collect();
    let answer: Vec<char> = answer.to_lowercase().chars().collect();
    let mut result = vec![Mark::Gray; guess.len()];
    let mut left: HashMap<char, i32> = HashMap::new();
    for (i, (&g, &a)) in guess.iter().zip(answer.iter()).enumerate() {
        if g == a {
            result[i] = Mark::Green;
        } else {
            *left.entry(a).or_insert(0) += 1;
        }
    }
    for (i, &g) in guess.iter().enumerate() {
        if result[i] != Mark::Green && left.get(&g).copied().unwrap_or(0) > 0 {
            result[i] = Mark::Yellow;
            *left.get_mut(&g).unwrap() -= 1;
        }
    }
    result
}

/// (正規化した言葉, エラー文) を返す。問題なければエラー文は None。
pub fn check_guess(word: &str, valid: &HashSet<String>) -> (String, Option<String>) {
    let w = word.trim().to_lowercase();
    if w.chars().count() != WORD_LEN || !w.bytes().all(|b| b.is_ascii_alphabetic()) {
        return (w, Some(format!("英字{WORD_LEN}文字で入力してください。")));
    }
    if !valid.contains(&w) {
        return (
            w.clone(),
            Some(format!(
                "「{}」は単語リストにありません（回数には数えません）。",
                w.to_uppercase()
            )),
        );
    }
    (w, None)
}

/// デイリーモードの日付キー（YYYY-MM-DD）。
pub fn daily_key(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// 日付シードで決まる、その日の全員共通の答え（Python版と同一結果）。
pub fn daily_answer(answers: &[String], key: &str) -> Option<String> {
    if answers.is_empty() {
        return None;
    }
    let seed: u32 = key.replace('-', "").parse().ok()?;
    let mut rng = PyRandom::new(seed);
    let idx = rng.choice_index(answers.len());
    Some(answers[idx].clone())
}

/// CPython `random.Random(int_seed)` の MT19937 再現（choice 用）。
/// シードは 32bit 1ワードに収まる値のみ対応（日付シードは常に収まる）。
struct PyRandom {
    mt: [u32; 624],
    index: usize,
}

impl PyRandom {
    fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        // init_genrand(19650218)
        mt[0] = 19650218;
        for i in 1..624 {
            mt[i] = 1812433253u32
                .wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        // init_by_array([seed])
        let key = [seed];
        let mut i = 1usize;
        let mut j = 0usize;
        for _ in 0..624 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
        mt[0] = 0x8000_0000;
        Self { mt, index: 624 }
    }

    fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
            let mut xa = y >> 1;
            if y & 1 != 0 {
                xa ^= 0x9908_b0df;
            }
            self.mt[i] = self.mt[(i + 397) % 624] ^ xa;
        }
        self.index = 0;
    }

    /// CPython の getrandbits(k)（k<=32）。
    fn getrandbits(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        self.next_u32() >> (32 - k)
    }

    /// CPython の _randbelow(n)。
    fn randbelow(&mut self, n: usize) -> usize {
        let k = 32 - (n as u32).leading_zeros(); // n.bit_length()（n>=1 前提）
        loop {
            let r = self.getrandbits(k) as usize;
            if r < n {
                return r;
            }
        }
    }

    fn choice_index(&mut self, len: usize) -> usize {
        self.randbelow(len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// みんなで（チャンネルのだれでも推理でき、6回は共有）
    Shared,
    /// ひとりで（始めた人だけ）
    Solo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    pub user_id: u64,
    pub word: String,
    pub colors: Vec<Mark>,
}

#[derive(Debug)]
pub struct WordleGame {
    pub channel_id: u64,
    pub guild_id: u64,
    pub host_id: u64,
    pub answer: String,
    pub mode: Mode,
    /// デイリーモードか（mode は Shared として扱う）
    pub daily: bool,
    pub date_key: Option<String>,
    pub guesses: Vec<Guess>,
    pub winner: Option<u64>,
    pub phase: Phase,
}

impl WordleGame {
    pub fn new(channel_id: u64, guild_id: u64, host_id: u64, answer: &str, mode: Mode) -> Self {
        Self {
            channel_id,
            guild_id,
            host_id,
            answer: answer.to_string(),
            mode,
            daily: false,
            date_key: None,
            guesses: Vec::new(),
            winner: None,
            phase: Phase::Playing,
        }
    }

    pub fn can_guess(&self, user_id: u64) -> bool {
        self.mode == Mode::Shared || user_id == self.host_id
    }

    pub fn over(&self) -> bool {
        self.winner.is_some() || self.guesses.len() >= MAX_GUESSES
    }

    /// 使った文字ごとの最良の色（緑>黄>灰）。
    pub fn letter_status(&self) -> HashMap<char, Mark> {
        let mut status: HashMap<char, Mark> = HashMap::new();
        for g in &self.guesses {
            for (c, col) in g.word.chars().zip(g.colors.iter()) {
                let e = status.entry(c).or_insert(*col);
                if col.rank() > e.rank() {
                    *e = *col;
                }
            }
        }
        status
    }

    /// 推理を1件適用する（Python版 submit_guess の判定部分）。
    /// 戻り値は色の並び。拒否・不正な単語は Err（表示文）。
    pub fn apply_guess(
        &mut self,
        user_id: u64,
        word: &str,
        valid: &HashSet<String>,
    ) -> Result<Vec<Mark>, String> {
        if self.phase != Phase::Playing || self.over() {
            return Err("このゲームは終わりました。".to_string());
        }
        if !self.can_guess(user_id) {
            return Err("ひとりで モードなので、始めた人だけが推理できます。".to_string());
        }
        let (w, error) = check_guess(word, valid);
        if let Some(e) = error {
            return Err(e);
        }
        let colors = score(&w, &self.answer);
        self.guesses.push(Guess {
            user_id,
            word: w.clone(),
            colors: colors.clone(),
        });
        if w == self.answer {
            self.winner = Some(user_id);
        }
        Ok(colors)
    }

    pub fn mark_finished(&mut self) {
        self.phase = Phase::Done;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid(words: &[&str]) -> HashSet<String> {
        words.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn score_all_green_and_all_gray() {
        assert_eq!(score("crane", "crane"), vec![Mark::Green; 5]);
        assert_eq!(score("xxxxx", "crane"), vec![Mark::Gray; 5]);
    }

    #[test]
    fn score_duplicate_letters_house_rules() {
        // 答え apple / 推理 poppy: 緑を先に確定し、残りの p は1つだけ黄
        assert_eq!(
            score("poppy", "apple"),
            vec![
                Mark::Yellow,
                Mark::Gray,
                Mark::Green,
                Mark::Gray,
                Mark::Gray
            ]
        );
        // 答え aabbc / 推理 aacaa
        assert_eq!(
            score("aacaa", "aabbc"),
            vec![
                Mark::Green,
                Mark::Green,
                Mark::Yellow,
                Mark::Gray,
                Mark::Gray
            ]
        );
    }

    #[test]
    fn score_is_case_insensitive() {
        assert_eq!(score("CRANE", "crane"), vec![Mark::Green; 5]);
    }

    #[test]
    fn check_guess_validation() {
        let v = valid(&["crane"]);
        let (w, err) = check_guess("  Crane ", &v);
        assert_eq!(w, "crane");
        assert!(err.is_none());
        let (_, err) = check_guess("abc", &v);
        assert_eq!(err.as_deref(), Some("英字5文字で入力してください。"));
        let (_, err) = check_guess("ab1de", &v);
        assert_eq!(err.as_deref(), Some("英字5文字で入力してください。"));
        let (_, err) = check_guess("zzzzz", &v);
        assert_eq!(
            err.as_deref(),
            Some("「ZZZZZ」は単語リストにありません（回数には数えません）。")
        );
    }

    #[test]
    fn daily_key_format() {
        assert_eq!(daily_key(2026, 12, 4), "2026-12-04");
        assert_eq!(daily_key(2026, 1, 5), "2026-01-05");
    }

    #[test]
    fn py_random_matches_cpython_choice() {
        // 実物の CPython で確認した期待値:
        // Random(20261204).choice(range(10)) == 7 / range(100) == 93 / range(2315) == 2008
        // Random(20250101).choice(range(5)) == 4
        assert_eq!(PyRandom::new(20261204).choice_index(10), 7);
        assert_eq!(PyRandom::new(20261204).choice_index(100), 93);
        assert_eq!(PyRandom::new(20261204).choice_index(2315), 2008);
        assert_eq!(PyRandom::new(20250101).choice_index(5), 4);
    }

    #[test]
    fn daily_answer_uses_date_seed() {
        let answers: Vec<String> = (0..2315).map(|i| format!("w{i:04}")).collect();
        assert_eq!(
            daily_answer(&answers, "2026-12-04").as_deref(),
            Some("w2008")
        );
    }

    #[test]
    fn game_flow_win_and_over() {
        let v = valid(&[
            "crane", "slate", "audio", "roate", "raise", "stare", "arise",
        ]);
        let mut g = WordleGame::new(1, 2, 99, "crane", Mode::Shared);
        assert!(g.can_guess(7));
        let colors = g.apply_guess(7, "slate", &v).unwrap();
        assert_eq!(colors.len(), 5);
        assert!(!g.over());
        g.apply_guess(8, "crane", &v).unwrap();
        assert_eq!(g.winner, Some(8));
        assert!(g.over());
        // 終了後は推理できない
        assert!(g.apply_guess(8, "slate", &v).is_err());
    }

    #[test]
    fn solo_mode_restricts_guessers() {
        let v = valid(&["crane"]);
        let mut g = WordleGame::new(1, 2, 99, "crane", Mode::Solo);
        assert!(!g.can_guess(7));
        assert_eq!(
            g.apply_guess(7, "crane", &v).unwrap_err(),
            "ひとりで モードなので、始めた人だけが推理できます。"
        );
        assert!(g.apply_guess(99, "crane", &v).is_ok());
    }

    #[test]
    fn invalid_word_does_not_consume_guess() {
        let v = valid(&["crane"]);
        let mut g = WordleGame::new(1, 2, 99, "crane", Mode::Shared);
        assert!(g.apply_guess(7, "zzzzz", &v).is_err());
        assert_eq!(g.guesses.len(), 0);
    }

    #[test]
    fn six_wrong_guesses_end_game() {
        let words = ["slate", "audio", "roate", "raise", "stare", "arise"];
        let v = valid(&words);
        let mut g = WordleGame::new(1, 2, 99, "crane", Mode::Shared);
        for w in words {
            g.apply_guess(7, w, &v).unwrap();
        }
        assert!(g.over());
        assert_eq!(g.winner, None);
    }

    #[test]
    fn letter_status_keeps_best_mark() {
        let v = valid(&["slate", "crane"]);
        let mut g = WordleGame::new(1, 2, 99, "crane", Mode::Shared);
        g.apply_guess(7, "slate", &v).unwrap();
        let st = g.letter_status();
        // slate vs crane: a は位置一致（緑）、それ以外は灰
        assert_eq!(st.get(&'a'), Some(&Mark::Green));
        assert_eq!(st.get(&'s'), Some(&Mark::Gray));
        assert_eq!(st.get(&'e'), Some(&Mark::Green));
    }
}
