//! お題しりとりの判定ロジックとゲーム状態。元: core/game/shiritori/cog.py
//!
//! 判定のしくみ（原文書の要約）:
//! - 答えはひらがな・カタカナだけ（漢字は読みが決められないため受け付けない）。
//! - `normalize`: カタカナ→ひらがな、小書き文字→大きい文字（ゃ→や、っ→つ）、
//!   長音「ー」→直前の文字の母音（「らーめん」→「らあめん」）。
//! - つながりは濁点・半濁点をゆるく見る（「か」「が」は同じ扱い）。
//! - 脱落: 「ん」で終わる／同じ言葉をもう一度言う／お題投票でNG多数。
//! - お題の判定: NG が OK より多いときだけ脱落。同数・無投票はセーフ。
//!
//! 募集・投票パネル・タイマー・再起動復旧は配線層の責務。

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

pub const RECRUIT_SECONDS: u64 = 60;
pub const TURN_SECONDS: u64 = 20;
pub const VOTE_SECONDS: u64 = 10;
pub const MIN_PLAYERS: usize = 3;
pub const MAX_PLAYERS: usize = 8;

/// お題と、その最初の言葉の候補。
pub const TOPICS: &[(&str, &[&str])] = &[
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

/// 小書き文字→大きい文字の対応（Python版 SMALL）。
fn small_to_large(c: char) -> char {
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

/// 文字の母音（Python版 VOWELS）。該当しなければ None。
fn vowel_of(c: char) -> Option<char> {
    const ROWS: &[(char, &str)] = &[
        ('あ', "あかさたなはまやらわがざだばぱ"),
        ('い', "いきしちにひみりぎじぢびぴ"),
        ('う', "うくすつぬふむゆるぐずづぶぷゔ"),
        ('え', "えけせてねへめれげぜでべぺ"),
        ('お', "おこそとのほもよろをごぞどぼぽ"),
    ];
    ROWS.iter()
        .find(|(_, row)| row.contains(c))
        .map(|(v, _)| *v)
}

/// カタカナ→ひらがな。
pub fn to_hiragana(text: &str) -> String {
    text.chars()
        .map(|c| {
            if ('ァ'..='ヶ').contains(&c) {
                char::from_u32(c as u32 - 0x60).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

/// ひらがな・カタカナ（と「ー」）だけでできた2文字以上の言葉か。
pub fn is_kana_word(text: &str) -> bool {
    let t = to_hiragana(text.trim());
    t.chars().count() >= 2 && t.chars().all(|c| ('ぁ'..='ゖ').contains(&c) || c == 'ー')
}

/// カタカナ→ひらがな、小書き→大きい文字、「ー」→直前の母音。
pub fn normalize(text: &str) -> String {
    let mut out: Vec<char> = Vec::new();
    for c in to_hiragana(text.trim()).chars().map(small_to_large) {
        if c == 'ー' {
            if let Some(&last) = out.last() {
                match vowel_of(last) {
                    Some(v) => out.push(v),
                    // 「ん」「ー」の後などは直前の文字をそのまま伸ばす
                    None => out.push(last),
                }
            }
            continue;
        }
        out.push(c);
    }
    out.into_iter().collect()
}

/// 濁点・半濁点を外す（が→か、ぱ→は）。Python版 `loose` の移植
/// （NFD分解して結合文字 U+3099/U+309A を除き、NFCで戻す）。
pub fn loose(text: &str) -> String {
    text.nfd()
        .filter(|&c| c != '\u{3099}' && c != '\u{309a}')
        .collect::<String>()
        .nfc()
        .collect()
}

/// 言葉の先頭のかな（濁点を外した正規形）。
pub fn first_kana(word: &str) -> String {
    let n = normalize(word);
    match n.chars().next() {
        Some(c) => loose(&c.to_string()),
        None => String::new(),
    }
}

/// 言葉の末尾のかな（濁点を外した正規形）。
pub fn last_kana(word: &str) -> String {
    let n = normalize(word);
    match n.chars().last() {
        Some(c) => loose(&c.to_string()),
        None => String::new(),
    }
}

/// 答えの判定結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckResult {
    /// つながった
    Ok,
    /// 数えずに言い直し
    Retry,
    /// 脱落
    Out,
}

/// 答えを判定する。(結果, 理由) を返す。Python版 `check_answer` の移植。
pub fn check_answer(
    prev: Option<&str>,
    word: &str,
    used: &HashSet<String>,
) -> (CheckResult, String) {
    if !is_kana_word(word) {
        return (
            CheckResult::Retry,
            "ひらがなかカタカナの2文字以上で答えてください。".to_string(),
        );
    }
    let norm = normalize(word);
    if let Some(prev) = prev {
        if first_kana(word) != last_kana(prev) {
            return (
                CheckResult::Retry,
                format!("「{}」から始まる言葉で答えてください。", last_kana(prev)),
            );
        }
    }
    if used.contains(&norm) {
        return (CheckResult::Out, "同じ言葉がもう出ています".to_string());
    }
    if norm.ends_with('ん') {
        return (CheckResult::Out, "「ん」で終わりました".to_string());
    }
    (CheckResult::Ok, String::new())
}

/// お題に合っているか。NG が OK より多いときだけ false（同数・無投票はセーフ）。
pub fn topic_verdict(ok_votes: u64, ng_votes: u64) -> bool {
    ng_votes <= ok_votes
}

/// ゲームの段階。Python版の文字列 "recruit" / "playing" / "done" に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Recruit,
    Playing,
    Done,
}

/// お題しりとり1ゲーム分の状態。Python版 `ShiritoriGame` の移植。
#[derive(Debug)]
pub struct ShiritoriGame {
    /// user_id（参加順＝手番の順）
    pub players: Vec<u64>,
    /// 脱落した user_id（順番）
    pub out: Vec<u64>,
    pub phase: Phase,
    pub topic: Option<String>,
    /// 直前に通った言葉
    pub last_word: Option<String>,
    /// 正規化した言葉
    pub used: HashSet<String>,
    /// (user_id, 言葉)
    pub history: Vec<(u64, String)>,
    pub turn_index: usize,
    /// 手番の user_id
    pub current: Option<u64>,
    /// 手番の人が出した言葉（受付後）
    pub answer: Option<String>,
}

impl ShiritoriGame {
    pub fn new(players: Vec<u64>) -> Self {
        Self {
            players,
            out: Vec::new(),
            phase: Phase::Recruit,
            topic: None,
            last_word: None,
            used: HashSet::new(),
            history: Vec::new(),
            turn_index: 0,
            current: None,
            answer: None,
        }
    }

    /// 生存している user_id（参加順）。
    pub fn alive(&self) -> Vec<u64> {
        self.players
            .iter()
            .filter(|uid| !self.out.contains(uid))
            .copied()
            .collect()
    }

    /// 次に手番が来る user_id。生存者が居なければ None。
    pub fn next_player(&self) -> Option<u64> {
        let alive = self.alive();
        if alive.is_empty() {
            None
        } else {
            Some(alive[self.turn_index % alive.len()])
        }
    }

    /// 手番の人を脱落させる。次の人が同じ添字に来るので turn_index は進めない。
    pub fn eliminate(&mut self, uid: u64) {
        let alive = self.alive();
        let idx = alive
            .iter()
            .position(|&u| u == uid)
            .expect("eliminate: uid is not alive");
        self.out.push(uid);
        if idx < self.turn_index % alive.len() {
            self.turn_index -= 1;
        }
        let remaining = self.alive().len();
        if remaining > 0 {
            self.turn_index %= remaining;
        }
    }

    /// 言葉を通して手番を進める。
    pub fn accept(&mut self, uid: u64, word: &str) {
        self.last_word = Some(word.to_string());
        self.used.insert(normalize(word));
        self.history.push((uid, word.to_string()));
        let alive = self.alive();
        let pos = alive
            .iter()
            .position(|&u| u == uid)
            .expect("accept: uid is not alive");
        self.turn_index = (pos + 1) % alive.len();
    }

    /// 手番の人の発言を答えとして受け付ける（Cog.handle_message の判定部分）。
    pub fn try_answer(&mut self, uid: u64, word: &str) -> AnswerAttempt {
        if self.phase != Phase::Playing || self.current != Some(uid) || self.answer.is_some() {
            return AnswerAttempt::Ignored;
        }
        let word = word.trim();
        let (result, reason) = check_answer(self.last_word.as_deref(), word, &self.used);
        if result == CheckResult::Retry {
            return AnswerAttempt::Retry(reason);
        }
        self.answer = Some(word.to_string());
        AnswerAttempt::Accepted
    }
}

/// 発言の受付結果。
#[derive(Debug, Clone, PartialEq)]
pub enum AnswerAttempt {
    /// 受け付けなかった（手番でない・進行中でない・回答済み）
    Ignored,
    /// 言い直し（理由つき）
    Retry(String),
    /// 受け付けた（脱落判定は進行側で行う）
    Accepted,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_bank() {
        assert_eq!(TOPICS.len(), 10);
        assert_eq!(TOPICS[0], ("食べ物", &["りんご", "すし"][..]));
        assert_eq!(TOPICS[9].0, "色");
    }

    #[test]
    fn normalize_cases() {
        // Python原本の実行結果（オラクル）
        assert_eq!(normalize("ラーメン"), "らあめん");
        assert_eq!(normalize("らーめん"), "らあめん");
        assert_eq!(normalize("すきー"), "すきい");
        assert_eq!(normalize("カレー"), "かれえ");
        assert_eq!(normalize("がくせい"), "がくせい");
        assert_eq!(normalize("キャベツ"), "きやべつ");
        assert_eq!(normalize("きゃべつ"), "きやべつ");
        assert_eq!(normalize("サル"), "さる");
        assert_eq!(normalize("さるー"), "さるう");
        assert_eq!(normalize("ジュース"), "じゆうす");
        assert_eq!(normalize("んー"), "んん"); // 母音を持たない文字はそのまま伸ばす
        assert_eq!(normalize("ー"), "");
    }

    #[test]
    fn first_last_kana_cases() {
        assert_eq!(first_kana("がくせい"), "か"); // 濁点はゆるく見る
        assert_eq!(last_kana("がくせい"), "い");
        assert_eq!(first_kana("ぱん"), "は");
        assert_eq!(last_kana("すきー"), "い"); // 末尾の「ー」は母音にする
        assert_eq!(last_kana("ラーメン"), "ん");
        assert_eq!(first_kana("ジュース"), "し"); // ジュ→じ→し
    }

    #[test]
    fn loose_cases() {
        assert_eq!(loose("が"), "か");
        assert_eq!(loose("ぱ"), "は");
        assert_eq!(loose("づ"), "つ");
        assert_eq!(loose("ば"), "は");
        assert_eq!(loose("か"), "か");
        assert_eq!(loose("ゔ"), "う");
    }

    #[test]
    fn is_kana_word_cases() {
        assert!(is_kana_word("りんご"));
        assert!(is_kana_word("リンゴ"));
        assert!(!is_kana_word("林檎")); // 漢字は不可
        assert!(!is_kana_word("あ")); // 2文字以上
        assert!(!is_kana_word("apple"));
        assert!(!is_kana_word(""));
    }

    #[test]
    fn check_answer_cases() {
        // Python原本の実行結果（オラクル）
        let mut used = HashSet::new();
        assert_eq!(
            check_answer(None, "りんご", &used),
            (CheckResult::Ok, String::new())
        );
        used.insert(normalize("りんご"));
        assert_eq!(
            check_answer(Some("りんご"), "ごりら", &used),
            (CheckResult::Ok, String::new())
        );
        let (r, reason) = check_answer(Some("りんご"), "すし", &used);
        assert_eq!(r, CheckResult::Retry);
        assert_eq!(reason, "「こ」から始まる言葉で答えてください。");
        assert_eq!(
            check_answer(Some("らくだ"), "だんごん", &used).0,
            CheckResult::Out // 「ん」で終わる
        );
        let mut used2 = HashSet::new();
        used2.insert(normalize("らくだ"));
        assert_eq!(
            check_answer(Some("ごりら"), "らくだ", &used2),
            (CheckResult::Out, "同じ言葉がもう出ています".to_string())
        );
        assert_eq!(check_answer(None, "林檎", &used).0, CheckResult::Retry);
        assert_eq!(check_answer(None, "あ", &used).0, CheckResult::Retry);
        // 濁点のゆるい一致でもつながる
        assert_eq!(
            check_answer(Some("さか"), "がくせい", &used).0,
            CheckResult::Ok
        );
        assert_eq!(check_answer(Some("すし"), "しか", &used).0, CheckResult::Ok);
    }

    #[test]
    fn topic_verdict_cases() {
        assert!(topic_verdict(0, 0));
        assert!(topic_verdict(2, 2)); // 同数はセーフ
        assert!(topic_verdict(3, 2));
        assert!(!topic_verdict(2, 3)); // NG多数だけ脱落
    }

    #[test]
    fn game_turn_flow() {
        // Python原本の実行結果（オラクル）
        let mut g = ShiritoriGame::new(vec![100, 101, 102]);
        assert_eq!(g.alive(), vec![100, 101, 102]);
        assert_eq!(g.next_player(), Some(100));
        g.accept(100, "りんご");
        assert_eq!(g.turn_index, 1);
        assert_eq!(g.next_player(), Some(101));
        assert_eq!(g.last_word.as_deref(), Some("りんご"));
        assert!(g.used.contains("りんご"));
        g.eliminate(101);
        assert_eq!(g.alive(), vec![100, 102]);
        assert_eq!(g.turn_index, 1);
        assert_eq!(g.next_player(), Some(102));
    }

    #[test]
    fn eliminate_before_turn_shifts_index() {
        // Python原本の実行結果（オラクル）: 手番より前の人を脱落させると添字が詰まる
        let mut g = ShiritoriGame::new(vec![100, 101, 102, 103]);
        g.turn_index = 2;
        g.eliminate(100);
        assert_eq!(g.out, vec![100]);
        assert_eq!(g.turn_index, 1);
        assert_eq!(g.next_player(), Some(102));
        g.eliminate(103);
        assert_eq!(g.alive(), vec![101, 102]);
        assert_eq!(g.turn_index, 1);
        assert_eq!(g.next_player(), Some(102));
    }

    #[test]
    fn try_answer_flow() {
        let mut g = ShiritoriGame::new(vec![100, 101, 102]);
        g.phase = Phase::Playing;
        g.last_word = Some("りんご".to_string());
        g.used.insert(normalize("りんご"));
        g.current = Some(100);
        // 手番でない人は無視
        assert_eq!(g.try_answer(101, "ごりら"), AnswerAttempt::Ignored);
        // 言い直し
        match g.try_answer(100, "すし") {
            AnswerAttempt::Retry(reason) => {
                assert_eq!(reason, "「こ」から始まる言葉で答えてください。")
            }
            other => panic!("expected Retry, got {other:?}"),
        }
        assert!(g.answer.is_none());
        // 受け付け
        assert_eq!(g.try_answer(100, "ごりら"), AnswerAttempt::Accepted);
        assert_eq!(g.answer.as_deref(), Some("ごりら"));
        // 回答済みは無視
        assert_eq!(g.try_answer(100, "らくだ"), AnswerAttempt::Ignored);
    }
}
