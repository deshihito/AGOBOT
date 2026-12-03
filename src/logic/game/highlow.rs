//! ハイ＆ロー（ソロ・ストリーク型）の純粋ロジック。元: core/game/highlow/highlow.py
//!
//! 52枚から1枚を見せ、次のカードが「高い/低い」を当て続ける。
//! 同点は引き分け: 外れにせず、その札を今のカードにして継続できる。
//! ただし同点札が山札の最後ならそこで終了（ストリーク保持）。

use rand::seq::SliceRandom;
use rand::Rng;

pub const SUITS: [&str; 4] = ["♠", "♥", "♦", "♣"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub rank: u8, // 2..=14 (11=J,12=Q,13=K,14=A)
    pub suit: &'static str,
}

pub fn rank_label(rank: u8) -> String {
    match rank {
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        14 => "A".to_string(),
        r => r.to_string(),
    }
}

pub fn card_label(card: &Card) -> String {
    format!("{}{}", card.suit, rank_label(card.rank))
}

pub fn new_deck<R: Rng>(rng: &mut R) -> Vec<Card> {
    let mut deck: Vec<Card> = (2..=14)
        .flat_map(|rank| SUITS.iter().map(move |&suit| Card { rank, suit }))
        .collect();
    deck.shuffle(rng);
    deck
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    High,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Correct,
    Wrong,
    Tie,
}

#[derive(Debug)]
pub struct HighLowGame {
    pub deck: Vec<Card>,
    pub current: Card,
    pub streak: u32,
    pub finished: bool,
    pub cleared: bool,
    pub last_drawn: Option<Card>,
    pub last_outcome: Option<Outcome>,
}

impl HighLowGame {
    pub fn new<R: Rng>(rng: &mut R) -> Self {
        let mut deck = new_deck(rng);
        let current = deck.pop().expect("deck has 52 cards");
        Self {
            deck,
            current,
            streak: 0,
            finished: false,
            cleared: false,
            last_drawn: None,
            last_outcome: None,
        }
    }

    pub fn remaining(&self) -> usize {
        self.deck.len()
    }

    /// 次のカードをめくる。正解なら true（同点は従来互換で false）。
    pub fn guess(&mut self, direction: Direction) -> bool {
        if self.finished || self.deck.is_empty() {
            return false;
        }
        let nxt = self.deck.pop().unwrap();
        self.last_drawn = Some(nxt);
        if nxt.rank == self.current.rank {
            self.last_outcome = Some(Outcome::Tie);
            self.current = nxt;
            if self.deck.is_empty() {
                self.finished = true;
            }
            return false;
        }
        let correct = match direction {
            Direction::High => nxt.rank > self.current.rank,
            Direction::Low => nxt.rank < self.current.rank,
        };
        self.current = nxt;
        self.last_outcome = Some(if correct {
            Outcome::Correct
        } else {
            Outcome::Wrong
        });
        if correct {
            self.streak += 1;
            if self.deck.is_empty() {
                self.finished = true;
                self.cleared = true;
            }
        } else {
            self.finished = true;
        }
        correct
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game_with_deck(deck_top_last: Vec<Card>) -> HighLowGame {
        // deck は pop() で末尾から引く。current は最後の要素。
        let mut deck = deck_top_last;
        let current = deck.pop().unwrap();
        HighLowGame {
            deck,
            current,
            streak: 0,
            finished: false,
            cleared: false,
            last_drawn: None,
            last_outcome: None,
        }
    }

    fn c(rank: u8) -> Card {
        Card { rank, suit: "♠" }
    }

    #[test]
    fn labels() {
        assert_eq!(rank_label(11), "J");
        assert_eq!(rank_label(14), "A");
        assert_eq!(rank_label(7), "7");
        assert_eq!(card_label(&c(13)), "♠K");
    }

    #[test]
    fn deck_is_52_unique() {
        let mut rng = StdRng::seed_from_u64(1);
        let deck = new_deck(&mut rng);
        assert_eq!(deck.len(), 52);
        let mut keys: Vec<(u8, &str)> = deck.iter().map(|c| (c.rank, c.suit)).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 52);
    }

    #[test]
    fn correct_high_increments_streak() {
        let mut g = game_with_deck(vec![c(9), c(5)]); // current=5, next=9
        assert!(g.guess(Direction::High));
        assert_eq!(g.streak, 1);
        assert_eq!(g.last_outcome, Some(Outcome::Correct));
        assert!(g.finished); // 山札を使い切った
        assert!(g.cleared);
    }

    #[test]
    fn wrong_ends_game() {
        let mut g = game_with_deck(vec![c(3), c(9), c(5)]);
        assert!(!g.guess(Direction::Low)); // 5 -> 9 は low で外れ
        assert_eq!(g.last_outcome, Some(Outcome::Wrong));
        assert!(g.finished);
        assert_eq!(g.streak, 0);
    }

    #[test]
    fn tie_continues_with_new_current() {
        let mut g = game_with_deck(vec![c(2), c(7), c(7)]);
        assert!(!g.guess(Direction::High)); // 7 -> 7 同点
        assert_eq!(g.last_outcome, Some(Outcome::Tie));
        assert!(!g.finished);
        assert_eq!(g.current.rank, 7);
        assert_eq!(g.streak, 0);
    }

    #[test]
    fn tie_on_last_card_finishes_keeping_streak() {
        let mut g = game_with_deck(vec![c(7), c(7)]);
        g.streak = 3;
        assert!(!g.guess(Direction::High));
        assert_eq!(g.last_outcome, Some(Outcome::Tie));
        assert!(g.finished);
        assert_eq!(g.streak, 3);
        assert!(!g.cleared);
    }
}
