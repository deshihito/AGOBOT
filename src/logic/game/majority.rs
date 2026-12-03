//! マジョリティ連想ゲームのお題バンクと集計ロジック。元: core/game/majority/majority.py
//!
//! お題に対して全員が答えを出し、同じ答えを書いた人数が多いほど得点。
//! 表記ゆれの吸収は「NFKC正規化＋前後の空白除去＋小文字化」まで（曖昧なマッチはしない）。
//! 得点は同じ答えの人数（自分を含む）で、1人だけの答えは 0 点。

use unicode_normalization::UnicodeNormalization;

pub const TOPICS: &[&str] = &[
    "赤い食べ物といえば？",
    "コンビニで買う飲み物といえば？",
    "動物園で一番人気の動物といえば？",
    "冬に食べたい鍋の具材といえば？",
    "学校の教科といえば？",
    "丸いものといえば？",
    "日本の都道府県といえば？",
    "誕生日ケーキに乗っているものといえば？",
    "雨の日に必要なものといえば？",
    "楽器といえば？",
    "スポーツといえば？",
    "黄色い果物といえば？",
    "朝ごはんの定番といえば？",
    "海の生き物といえば？",
    "四季の中で一番人気の季節は？",
    "カレーの辛さの好みは？",
    "文房具といえば？",
    "乗り物といえば？",
    "花といえば？",
    "甘いお菓子といえば？",
    "休みの日にすることといえば？",
    "色といえば？",
    "犬の名前で多そうなのは？",
    "魔法で使ってみたい能力といえば？",
    "寿司のネタといえば？",
];

/// 表記ゆれの正規化（NFKC＋前後空白除去＋小文字化）。
pub fn normalize_answer(text: &str) -> String {
    let nfkc: String = text.nfkc().collect();
    nfkc.trim().to_lowercase()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerEntry {
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TallyResult {
    /// (正規化した答え, その答えを書いた user_id のリスト) ※初出順
    pub groups: Vec<(String, Vec<u64>)>,
    /// (user_id, 獲得点) ※参加順
    pub gained: Vec<(u64, i32)>,
}

#[derive(Debug)]
pub struct MajoritySession {
    pub topics: Vec<String>,
    /// 参加順を保持する (user_id, entry)
    pub players: Vec<(u64, PlayerEntry)>,
    /// 現在のラウンド番号（開始前は -1）
    pub index: i64,
    /// user_id -> 表示用の元の答え（提出順）
    pub answers: Vec<(u64, String)>,
    pub finished: bool,
}

impl MajoritySession {
    pub fn new(topics: &[String]) -> Self {
        Self {
            topics: topics.to_vec(),
            players: Vec::new(),
            index: -1,
            answers: Vec::new(),
            finished: false,
        }
    }

    fn player_pos(&self, user_id: u64) -> Option<usize> {
        self.players.iter().position(|&(uid, _)| uid == user_id)
    }

    pub fn add_player(&mut self, user_id: u64) -> bool {
        if self.player_pos(user_id).is_some() {
            return false;
        }
        self.players.push((user_id, PlayerEntry::default()));
        true
    }

    pub fn score_of(&self, user_id: u64) -> Option<i32> {
        self.player_pos(user_id).map(|i| self.players[i].1.score)
    }

    pub fn current_topic(&self) -> Option<&str> {
        if self.index >= 0 && (self.index as usize) < self.topics.len() {
            Some(&self.topics[self.index as usize])
        } else {
            None
        }
    }

    /// 次のラウンドへ。お題が尽きたら finished にして None を返す。
    pub fn next_round(&mut self) -> Option<String> {
        self.index += 1;
        self.answers.clear();
        if self.index as usize >= self.topics.len() {
            self.finished = true;
            return None;
        }
        self.current_topic().map(|s| s.to_string())
    }

    pub fn submit(&mut self, user_id: u64, answer: &str) -> bool {
        if self.finished || self.current_topic().is_none() {
            return false;
        }
        if normalize_answer(answer).is_empty() {
            return false;
        }
        if self.answers.iter().any(|&(uid, _)| uid == user_id) {
            return false;
        }
        self.add_player(user_id);
        self.answers.push((user_id, answer.to_string()));
        true
    }

    pub fn all_answered(&self) -> bool {
        !self.players.is_empty()
            && self
                .players
                .iter()
                .all(|&(uid, _)| self.answers.iter().any(|&(a, _)| a == uid))
    }

    /// 集計して得点を加算する（Python版と同じく、呼ぶたびに加算される）。
    pub fn tally(&mut self) -> TallyResult {
        let mut groups: Vec<(String, Vec<u64>)> = Vec::new();
        for (uid, raw) in &self.answers {
            let key = normalize_answer(raw);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, members)) => members.push(*uid),
                None => groups.push((key, vec![*uid])),
            }
        }
        let mut gained = Vec::new();
        for i in 0..self.players.len() {
            let uid = self.players[i].0;
            let raw = self
                .answers
                .iter()
                .find(|&&(a, _)| a == uid)
                .map(|(_, s)| s.clone());
            let pts = match raw {
                None => 0,
                Some(raw) => {
                    let key = normalize_answer(&raw);
                    let count = groups
                        .iter()
                        .find(|(k, _)| *k == key)
                        .map(|(_, m)| m.len())
                        .unwrap_or(0) as i32;
                    if count >= 2 {
                        count
                    } else {
                        0
                    }
                }
            };
            self.players[i].1.score += pts;
            gained.push((uid, pts));
        }
        TallyResult { groups, gained }
    }

    /// (user_id, スコア) をスコア降順・同点は user_id 昇順で返す。
    pub fn standings(&self) -> Vec<(u64, i32)> {
        let mut rows: Vec<(u64, i32)> = self
            .players
            .iter()
            .map(|&(uid, e)| (uid, e.score))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows
    }

    pub fn winners(&self) -> Vec<u64> {
        let rows = self.standings();
        if rows.is_empty() || rows[0].1 <= 0 {
            return Vec::new();
        }
        let top = rows[0].1;
        rows.iter()
            .filter(|&&(_, s)| s == top)
            .map(|&(uid, _)| uid)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> MajoritySession {
        MajoritySession::new(&["お題1".to_string(), "お題2".to_string()])
    }

    #[test]
    fn topics_bank() {
        assert_eq!(TOPICS.len(), 25);
        assert_eq!(TOPICS[0], "赤い食べ物といえば？");
    }

    #[test]
    fn normalize_cases() {
        assert_eq!(normalize_answer("  Sushi "), "sushi");
        // NFKC: 全角英字→半角、半角カナ→全角カナ
        assert_eq!(normalize_answer("ＳＵＳＨＩ"), "sushi");
        assert_eq!(normalize_answer("ｽｼ"), "スシ");
        assert_eq!(normalize_answer("　"), "");
    }

    #[test]
    fn flow_and_scoring() {
        let mut s = session();
        assert_eq!(s.current_topic(), None);
        assert!(!s.submit(1, "りんご")); // ラウンド開始前は提出不可
        assert_eq!(s.next_round().as_deref(), Some("お題1"));
        assert!(s.submit(1, "りんご"));
        assert!(s.submit(2, " リンゴ "));
        assert!(s.submit(3, "りんご"));
        assert!(s.submit(4, "バナナ"));
        assert!(!s.submit(1, "みかん")); // 二重提出は不可
        assert!(!s.submit(5, "  ")); // 空答えは不可
        assert!(s.all_answered());
        let t = s.tally();
        // りんご/リンゴはNFKC+小文字化では別物（カナはそのまま）。りんご組は2人
        let gained: std::collections::HashMap<u64, i32> = t.gained.iter().cloned().collect();
        assert_eq!(gained[&1], 2);
        assert_eq!(gained[&3], 2);
        assert_eq!(gained[&2], 0); // 「リンゴ」単独
        assert_eq!(gained[&4], 0); // 1人だけは0点
        assert_eq!(s.standings()[0], (1, 2));
        assert_eq!(s.winners(), vec![1, 3]);
    }

    #[test]
    fn same_answer_group_of_three_scores_three() {
        let mut s = session();
        s.next_round();
        for uid in [10, 20, 30] {
            assert!(s.submit(uid, "CAT"));
        }
        let t = s.tally();
        assert!(t.gained.iter().all(|&(_, p)| p == 3));
        assert_eq!(t.groups.len(), 1);
        assert_eq!(t.groups[0].1.len(), 3);
    }

    #[test]
    fn rounds_exhaustion_finishes() {
        let mut s = session();
        assert!(s.next_round().is_some());
        assert!(s.next_round().is_some());
        assert!(s.next_round().is_none());
        assert!(s.finished);
    }

    #[test]
    fn add_player_dedup() {
        let mut s = session();
        assert!(s.add_player(1));
        assert!(!s.add_player(1));
    }
}
