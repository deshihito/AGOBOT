//! 神経衰弱の純粋ロジック。元: core/game/shinkei/cog.py の ShinkeiGame / deal / row_of
//!
//! 裏向きのカードを2枚ずつめくって、同じ絵のペアを集めるゲーム。
//! カードは24枚（12ペア）。そろえば得点してもう一度、外れたら次の人へ。
//! 全部そろったらペア数の一番多い人の勝ち（同点は全員勝ち）。
//! 盤面表示（score_text 等）と手番タイマー・代行は配線層の責務。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const RECRUIT_SECONDS: u64 = 30;
pub const TURN_SECONDS: u64 = 30;
pub const REVEAL_SECONDS: u64 = 2;
pub const MIN_PLAYERS: usize = 1;
pub const MAX_PLAYERS: usize = 6;
pub const PAIRS: usize = 12;
/// 行ごとのカード枚数（合計24枚。Discordのボタン上限25個に収めるための分割）
pub const ROW_SIZES: [usize; 5] = [5, 5, 5, 5, 4];
/// カードの面（絵文字は使わない）
pub const SYMBOLS: [char; 12] = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L'];
pub const BACK: &str = "?";

/// カード24枚（各シンボル2枚）をシャッフルして配る。
pub fn deal<R: Rng>(rng: &mut R) -> Vec<char> {
    let mut cards: Vec<char> = SYMBOLS[..PAIRS].iter().flat_map(|&s| [s, s]).collect();
    cards.shuffle(rng);
    cards
}

/// カード番号が何行目（0始まり）か。範囲外は None
/// （Python版は IndexError を送出する。呼び出し側で扱えるよう None に変えた）。
pub fn row_of(index: usize) -> Option<usize> {
    let mut total = 0;
    for (row, size) in ROW_SIZES.iter().enumerate() {
        total += size;
        if index < total {
            return Some(row);
        }
    }
    None
}

/// ゲームの段階。Python版の文字列 "recruit" / "playing" / "done" に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Recruit,
    Playing,
    Done,
}

/// めくった結果。Python版 `flip` の戻り値文字列に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlipResult {
    First,
    Match,
    Miss,
    Invalid,
}

/// 神経衰弱1ゲーム分の状態。Python版 `ShinkeiGame` の移植（表示・タイマーを除く）。
#[derive(Debug)]
pub struct ShinkeiGame {
    /// user_id（参加順＝手番の順）
    pub players: Vec<u64>,
    pub cards: Vec<char>,
    /// カード番号 -> そろえた user_id
    pub matched: HashMap<usize, u64>,
    /// この手番でめくったカード（0〜2枚）
    pub face_up: Vec<usize>,
    /// user_id -> そろえたペア数
    pub scores: HashMap<u64, i64>,
    pub turn_index: usize,
    pub phase: Phase,
    /// この手番が終わった（外れ・時間切れ）
    pub turn_done: bool,
}

impl ShinkeiGame {
    /// カードを指定して作る（テスト・復旧用）。None なら deal する。
    pub fn new<R: Rng>(players: Vec<u64>, cards: Option<Vec<char>>, rng: &mut R) -> Self {
        Self {
            players,
            cards: cards.unwrap_or_else(|| deal(rng)),
            matched: HashMap::new(),
            face_up: Vec::new(),
            scores: HashMap::new(),
            turn_index: 0,
            phase: Phase::Recruit,
            turn_done: false,
        }
    }

    /// 手番の順（参加順）。
    pub fn order(&self) -> &[u64] {
        &self.players
    }

    /// 現在の手番。参加者が居なければ None。
    pub fn current(&self) -> Option<u64> {
        if self.players.is_empty() {
            None
        } else {
            Some(self.players[self.turn_index % self.players.len()])
        }
    }

    /// 全部そろったか。
    pub fn finished(&self) -> bool {
        self.matched.len() == self.cards.len()
    }

    /// いまめくれるカードの番号。
    pub fn hidden(&self) -> Vec<usize> {
        (0..self.cards.len())
            .filter(|i| !self.matched.contains_key(i) && !self.face_up.contains(i))
            .collect()
    }

    /// カードをめくる。
    pub fn flip(&mut self, uid: u64, index: usize) -> FlipResult {
        if self.phase != Phase::Playing
            || Some(uid) != self.current()
            || self.face_up.len() >= 2
            || !self.hidden().contains(&index)
        {
            return FlipResult::Invalid;
        }
        self.face_up.push(index);
        if self.face_up.len() == 1 {
            return FlipResult::First;
        }
        let (a, b) = (self.face_up[0], self.face_up[1]);
        if self.cards[a] == self.cards[b] {
            self.matched.insert(a, uid);
            self.matched.insert(b, uid);
            *self.scores.entry(uid).or_insert(0) += 1;
            self.face_up.clear();
            FlipResult::Match
        } else {
            FlipResult::Miss
        }
    }

    /// 手番を次へ進める（めくったカードは裏に戻る）。
    pub fn next_turn(&mut self) {
        self.face_up.clear();
        if !self.players.is_empty() {
            self.turn_index = (self.turn_index + 1) % self.players.len();
        }
    }

    /// ペア数が最大の user_id（参加順）。スコア記録が無ければ空。
    pub fn winners(&self) -> Vec<u64> {
        if self.scores.is_empty() {
            return Vec::new();
        }
        let best = *self.scores.values().max().unwrap();
        self.players
            .iter()
            .filter(|uid| self.scores.get(uid).copied().unwrap_or(0) == best)
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn paired_cards() -> Vec<char> {
        "AABBCCDDEEFFGGHHIIJJKKLL".chars().collect()
    }

    fn game() -> ShinkeiGame {
        let mut rng = StdRng::seed_from_u64(0);
        let mut g = ShinkeiGame::new(vec![100, 101], Some(paired_cards()), &mut rng);
        g.phase = Phase::Playing;
        g
    }

    #[test]
    fn row_of_boundaries() {
        // Python原本の実行結果（オラクル）
        let cases = [
            (0, 0),
            (4, 0),
            (5, 1),
            (9, 1),
            (10, 2),
            (14, 2),
            (15, 3),
            (19, 3),
            (20, 4),
            (23, 4),
        ];
        for (index, row) in cases {
            assert_eq!(row_of(index), Some(row), "index={index}");
        }
        assert_eq!(row_of(24), None);
    }

    #[test]
    fn deal_composition() {
        let mut rng = StdRng::seed_from_u64(1);
        let cards = deal(&mut rng);
        assert_eq!(cards.len(), 24);
        for s in SYMBOLS {
            assert_eq!(cards.iter().filter(|&&c| c == s).count(), 2);
        }
    }

    #[test]
    fn flip_flow() {
        // Python原本の実行結果（オラクル）を再現
        let mut g = game();
        assert_eq!(g.current(), Some(100));
        assert_eq!(g.hidden().len(), 24);
        assert!(!g.finished());
        assert_eq!(g.flip(101, 0), FlipResult::Invalid); // 他人の番
        assert_eq!(g.flip(100, 0), FlipResult::First);
        assert_eq!(g.face_up, vec![0]);
        assert_eq!(g.flip(100, 0), FlipResult::Invalid); // 同じカードはめくれない
        assert_eq!(g.flip(100, 1), FlipResult::Match);
        assert_eq!(g.scores.get(&100), Some(&1));
        assert!(g.face_up.is_empty());
        assert_eq!(g.matched.len(), 2);
        g.next_turn();
        assert_eq!(g.current(), Some(101));
        assert_eq!(g.flip(101, 2), FlipResult::First);
        assert_eq!(g.flip(101, 4), FlipResult::Miss);
        assert_eq!(g.face_up, vec![2, 4]); // 外れた2枚は next_turn まで表のまま
        g.next_turn();
        assert_eq!(g.current(), Some(100));
        assert!(g.face_up.is_empty());
        assert_eq!(g.winners(), vec![100]);
    }

    #[test]
    fn flip_requires_playing_phase() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut g = ShinkeiGame::new(vec![100], Some(paired_cards()), &mut rng);
        assert_eq!(g.phase, Phase::Recruit);
        assert_eq!(g.flip(100, 0), FlipResult::Invalid);
    }

    #[test]
    fn full_game_finishes() {
        let mut g = game();
        while !g.finished() {
            let hid = g.hidden();
            let a = hid[0];
            let b = *hid[1..]
                .iter()
                .find(|&&i| g.cards[i] == g.cards[a])
                .unwrap();
            let cur = g.current().unwrap();
            assert_eq!(g.flip(cur, a), FlipResult::First);
            assert_eq!(g.flip(cur, b), FlipResult::Match);
        }
        assert!(g.finished());
        assert_eq!(g.scores.get(&100).copied().unwrap_or(0), 12);
        assert_eq!(g.winners(), vec![100]);
    }

    #[test]
    fn winners_tie_and_empty() {
        let mut g = game();
        assert!(g.winners().is_empty()); // スコア記録なしは空
        g.scores.insert(100, 3);
        g.scores.insert(101, 3);
        assert_eq!(g.winners(), vec![100, 101]); // 同点は全員勝ち
        g.scores.insert(101, 4);
        assert_eq!(g.winners(), vec![101]);
    }
}
