//! じゃんけん判定ロジック。元: core/game/janken/cog.py の judge / BEATS / HANDS
//!
//! 賭け金預かり（escrow）と募集フローは Discord 配線側。ここは純粋判定のみ。

use std::collections::HashMap;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hand {
    Rock,
    Scissors,
    Paper,
}

impl Hand {
    pub fn label(self) -> &'static str {
        match self {
            Hand::Rock => "✊ グー",
            Hand::Scissors => "✌ チョキ",
            Hand::Paper => "✋ パー",
        }
    }

    pub fn beats(self) -> Hand {
        match self {
            Hand::Rock => Hand::Scissors,
            Hand::Scissors => Hand::Paper,
            Hand::Paper => Hand::Rock,
        }
    }

    pub const ALL: [Hand; 3] = [Hand::Rock, Hand::Scissors, Hand::Paper];
}

/// {user_id: 手} から勝った人のリストを返す。あいこ（1種 or 3種）なら空。
pub fn judge(choices: &HashMap<u64, Hand>) -> Vec<u64> {
    let kinds: HashSet<Hand> = choices.values().cloned().collect();
    if kinds.len() != 2 {
        return Vec::new();
    }
    let mut it = kinds.iter();
    let (a, b) = (*it.next().unwrap(), *it.next().unwrap());
    let win = if a.beats() == b { a } else { b };
    choices
        .iter()
        .filter(|(_, &h)| h == win)
        .map(|(&uid, _)| uid)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(u64, Hand)]) -> HashMap<u64, Hand> {
        pairs.iter().cloned().collect()
    }

    #[test]
    fn rock_beats_scissors() {
        let mut w = judge(&map(&[(1, Hand::Rock), (2, Hand::Scissors)]));
        w.sort();
        assert_eq!(w, vec![1]);
    }

    #[test]
    fn draw_cases() {
        assert!(judge(&map(&[(1, Hand::Rock), (2, Hand::Rock)])).is_empty());
        assert!(judge(&map(&[
            (1, Hand::Rock),
            (2, Hand::Scissors),
            (3, Hand::Paper)
        ]))
        .is_empty());
        assert!(judge(&HashMap::new()).is_empty());
    }

    #[test]
    fn multiple_winners() {
        let mut w = judge(&map(&[(1, Hand::Paper), (2, Hand::Paper), (3, Hand::Rock)]));
        w.sort();
        assert_eq!(w, vec![1, 2]);
    }
}
