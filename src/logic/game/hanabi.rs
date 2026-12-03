//! 「花火大会」（Hanabi 系の協力カードゲーム）の純ロジック。元: core/game/hanabi/hanabi.py
//!
//! - 5色×数字1〜5。枚数構成は 1×3, 2×2, 3×2, 4×2, 5×1（色ごとに10枚、計50枚）。
//! - 自分の手札は自分だけ見えない。各カードについて「ヒントで判明した色/数字」だけを
//!   knowledge として保持する（v1: 否定情報は保持しない簡略化。Python版と同じ）。
//! - アクション: 出す / 捨てる（ヒント+1） / ヒント（対象者の全該当カードに色か数字を伝える、ヒント-1）。
//! - ミス3回で終了。山札が尽きたら全員あと1手ずつで終了。スコアは完成した花火の合計。

use rand::seq::SliceRandom;
use rand::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Red,
    Blue,
    Yellow,
    Green,
    White,
}

impl Color {
    pub const ALL: [Color; 5] = [
        Color::Red,
        Color::Blue,
        Color::Yellow,
        Color::Green,
        Color::White,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Color::Red => "赤",
            Color::Blue => "青",
            Color::Yellow => "黄",
            Color::Green => "緑",
            Color::White => "白",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Color::Red => "🟥",
            Color::Blue => "🟦",
            Color::Yellow => "🟨",
            Color::Green => "🟩",
            Color::White => "⬜",
        }
    }
}

/// 枚数構成: 数字 -> その色での枚数
pub fn count_for(number: u8) -> usize {
    match number {
        1 => 3,
        2..=4 => 2,
        5 => 1,
        _ => 0,
    }
}

pub const MAX_HINTS: u32 = 8;
pub const MAX_FUSE: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub color: Color,
    pub number: u8,
}

pub fn build_deck<R: Rng>(rng: &mut R) -> Vec<Card> {
    let mut deck: Vec<Card> = Color::ALL
        .iter()
        .flat_map(|&color| {
            (1..=5).flat_map(move |num| {
                std::iter::repeat_n(Card { color, number: num }, count_for(num))
            })
        })
        .collect();
    deck.shuffle(rng);
    deck
}

pub fn hand_size(player_count: usize) -> usize {
    if player_count <= 3 {
        5
    } else {
        4
    }
}

/// ヒントで判明した情報（未判明は None）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Knowledge {
    pub color: Option<Color>,
    pub number: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hint {
    Color(Color),
    Number(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayResult {
    pub ok: bool,
    pub card: Option<Card>,
    pub success: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscardResult {
    pub ok: bool,
    pub card: Option<Card>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintResult {
    pub ok: bool,
    pub matched: Vec<usize>,
    pub reason: Option<String>,
}

#[derive(Debug)]
pub struct HanabiGame {
    pub players: Vec<u64>,
    pub deck: Vec<Card>,
    pub hands: Vec<Vec<Card>>,
    pub knowledge: Vec<Vec<Knowledge>>,
    /// 色ごとの完成した花火の高さ（Color::ALL の順）
    pub piles: [u8; 5],
    pub discards: Vec<Card>,
    pub hints: u32,
    pub fuse: i32,
    pub turn: usize,
    pub final_turns_left: Option<usize>,
    pub finished: bool,
    pub fail_reason: Option<String>,
}

impl HanabiGame {
    pub fn new<R: Rng>(players: &[u64], rng: &mut R) -> Result<Self, String> {
        if !(2..=5).contains(&players.len()) {
            return Err("2〜5人必要です".to_string());
        }
        let mut deck = build_deck(rng);
        let size = hand_size(players.len());
        let mut hands = Vec::new();
        for _ in players {
            let mut hand = Vec::new();
            for _ in 0..size {
                hand.push(deck.pop().expect("deck has 50 cards"));
            }
            hands.push(hand);
        }
        let knowledge = hands
            .iter()
            .map(|h| vec![Knowledge::default(); h.len()])
            .collect();
        Ok(Self {
            players: players.to_vec(),
            deck,
            hands,
            knowledge,
            piles: [0; 5],
            discards: Vec::new(),
            hints: MAX_HINTS,
            fuse: MAX_FUSE,
            turn: 0,
            final_turns_left: None,
            finished: false,
            fail_reason: None,
        })
    }

    fn player_index(&self, user_id: u64) -> Option<usize> {
        self.players.iter().position(|&p| p == user_id)
    }

    pub fn current(&self) -> u64 {
        self.players[self.turn % self.players.len()]
    }

    pub fn score(&self) -> u32 {
        self.piles.iter().map(|&p| p as u32).sum()
    }

    fn after_action(&mut self, actor: usize) {
        if self.fuse <= 0 {
            self.finished = true;
            self.fail_reason = Some("導火線が尽きました（ミス3回）".to_string());
            return;
        }
        if self.score() >= 25 {
            self.finished = true;
            return;
        }
        // 山札から補充
        if let Some(card) = self.deck.pop() {
            self.hands[actor].push(card);
            self.knowledge[actor].push(Knowledge::default());
            if self.deck.is_empty() && self.final_turns_left.is_none() {
                self.final_turns_left = Some(self.players.len());
            }
        } else if let Some(left) = self.final_turns_left {
            let left = left - 1;
            self.final_turns_left = Some(left);
            if left == 0 {
                self.finished = true;
                return;
            }
        }
        self.turn += 1;
    }

    fn take(&mut self, player: usize, index: usize) -> Card {
        self.knowledge[player].remove(index);
        self.hands[player].remove(index)
    }

    pub fn play(&mut self, user_id: u64, index: usize) -> PlayResult {
        let ng = PlayResult {
            ok: false,
            card: None,
            success: false,
        };
        if self.finished || user_id != self.current() {
            return ng;
        }
        let p = self.player_index(user_id).unwrap();
        if index >= self.hands[p].len() {
            return ng;
        }
        let card = self.take(p, index);
        let pile = &mut self.piles[card.color as usize];
        let success = card.number == *pile + 1;
        if success {
            *pile = card.number;
            if card.number == 5 && self.hints < MAX_HINTS {
                self.hints += 1;
            }
        } else {
            self.discards.push(card);
            self.fuse -= 1;
        }
        self.after_action(p);
        PlayResult {
            ok: true,
            card: Some(card),
            success,
        }
    }

    pub fn discard(&mut self, user_id: u64, index: usize) -> DiscardResult {
        let ng = DiscardResult {
            ok: false,
            card: None,
            reason: None,
        };
        if self.finished || user_id != self.current() {
            return ng;
        }
        let p = self.player_index(user_id).unwrap();
        if index >= self.hands[p].len() {
            return ng;
        }
        if self.hints >= MAX_HINTS {
            return DiscardResult {
                ok: false,
                card: None,
                reason: Some("ヒントが満タンのときは捨てられません".to_string()),
            };
        }
        let card = self.take(p, index);
        self.discards.push(card);
        self.hints += 1;
        self.after_action(p);
        DiscardResult {
            ok: true,
            card: Some(card),
            reason: None,
        }
    }

    /// 対象者の該当カード全てに情報を付ける。
    pub fn hint(&mut self, giver: u64, target: u64, hint: Hint) -> HintResult {
        let ng = HintResult {
            ok: false,
            matched: Vec::new(),
            reason: None,
        };
        if self.finished || giver != self.current() || target == giver {
            return ng;
        }
        let Some(t) = self.player_index(target) else {
            return ng;
        };
        if self.hints == 0 {
            return HintResult {
                ok: false,
                matched: Vec::new(),
                reason: Some("ヒントがありません".to_string()),
            };
        }
        let mut matched = Vec::new();
        for (i, card) in self.hands[t].iter().enumerate() {
            let hit = match hint {
                Hint::Color(c) => card.color == c,
                Hint::Number(n) => card.number == n,
            };
            if hit {
                matched.push(i);
                match hint {
                    Hint::Color(c) => self.knowledge[t][i].color = Some(c),
                    Hint::Number(n) => self.knowledge[t][i].number = Some(n),
                }
            }
        }
        if matched.is_empty() {
            return HintResult {
                ok: false,
                matched: Vec::new(),
                reason: Some("該当するカードがありません".to_string()),
            };
        }
        self.hints -= 1;
        let g = self.player_index(giver).unwrap();
        self.after_action(g);
        HintResult {
            ok: true,
            matched,
            reason: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn deck_composition() {
        let mut r = rng();
        let deck = build_deck(&mut r);
        assert_eq!(deck.len(), 50);
        for color in Color::ALL {
            for num in 1..=5u8 {
                let n = deck
                    .iter()
                    .filter(|c| c.color == color && c.number == num)
                    .count();
                assert_eq!(n, count_for(num), "{color:?} {num}");
            }
        }
    }

    #[test]
    fn hand_size_rule() {
        assert_eq!(hand_size(2), 5);
        assert_eq!(hand_size(3), 5);
        assert_eq!(hand_size(4), 4);
        assert_eq!(hand_size(5), 4);
    }

    #[test]
    fn new_game_validation_and_deal() {
        let mut r = rng();
        assert!(HanabiGame::new(&[1], &mut r).is_err());
        assert!(HanabiGame::new(&[1, 2, 3, 4, 5, 6], &mut r).is_err());
        let g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        assert_eq!(g.hands[0].len(), 5);
        assert_eq!(g.hands[1].len(), 5);
        assert_eq!(g.deck.len(), 40);
        assert_eq!(g.hints, MAX_HINTS);
        assert_eq!(g.fuse, MAX_FUSE);
        assert_eq!(g.current(), 10);
        assert_eq!(g.score(), 0);
    }

    #[test]
    fn play_success_and_failure() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        // 手札を差し替えて決定的に検証する
        g.hands[0][0] = Card {
            color: Color::Red,
            number: 1,
        };
        let res = g.play(10, 0);
        assert!(res.ok && res.success);
        assert_eq!(g.piles[Color::Red as usize], 1);
        assert_eq!(g.current(), 20);
        // 失敗: 場が1のところに3を出す
        g.hands[1][0] = Card {
            color: Color::Red,
            number: 3,
        };
        let res = g.play(20, 0);
        assert!(res.ok && !res.success);
        assert_eq!(g.fuse, MAX_FUSE - 1);
        assert_eq!(g.discards.len(), 1);
    }

    #[test]
    fn play_out_of_turn_rejected() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        assert!(!g.play(20, 0).ok);
        assert!(!g.play(10, 99).ok);
    }

    #[test]
    fn play_five_restores_hint() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        g.hints = 5;
        g.piles[Color::Blue as usize] = 4;
        g.hands[0][0] = Card {
            color: Color::Blue,
            number: 5,
        };
        let res = g.play(10, 0);
        assert!(res.ok && res.success);
        assert_eq!(g.hints, 6);
    }

    #[test]
    fn discard_blocked_at_full_hints() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        let res = g.discard(10, 0);
        assert!(!res.ok);
        assert_eq!(
            res.reason.as_deref(),
            Some("ヒントが満タンのときは捨てられません")
        );
        g.hints = 3;
        let res = g.discard(10, 0);
        assert!(res.ok);
        assert_eq!(g.hints, 4);
        assert_eq!(g.discards.len(), 1);
    }

    #[test]
    fn hint_marks_all_matching() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        g.hands[1] = vec![
            Card {
                color: Color::Red,
                number: 1,
            },
            Card {
                color: Color::Blue,
                number: 1,
            },
            Card {
                color: Color::Green,
                number: 2,
            },
        ];
        g.knowledge[1] = vec![Knowledge::default(); 3];
        let res = g.hint(10, 20, Hint::Number(1));
        assert!(res.ok);
        assert_eq!(res.matched, vec![0, 1]);
        assert_eq!(g.knowledge[1][0].number, Some(1));
        assert_eq!(g.knowledge[1][2].number, None);
        assert_eq!(g.hints, MAX_HINTS - 1);
        // 該当なしはヒントを消費しない
        let res = g.hint(20, 10, Hint::Color(Color::White));
        // 20 の手札に白があるかは乱数依存なので、結果の整合性だけ確認
        if !res.ok {
            assert_eq!(res.reason.as_deref(), Some("該当するカードがありません"));
        }
    }

    #[test]
    fn hint_no_match_consumes_nothing() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        g.hands[1] = vec![Card {
            color: Color::Red,
            number: 1,
        }];
        g.knowledge[1] = vec![Knowledge::default()];
        let before = g.hints;
        let res = g.hint(10, 20, Hint::Color(Color::White));
        assert!(!res.ok);
        assert_eq!(g.hints, before);
        assert_eq!(g.turn, 0);
    }

    #[test]
    fn three_misses_finish_game() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        for i in 0..3 {
            let cur = g.current();
            let p = g.player_index(cur).unwrap();
            g.hands[p][0] = Card {
                color: Color::Red,
                number: 5,
            };
            let res = g.play(cur, 0);
            assert!(res.ok && !res.success, "miss {i}");
        }
        assert!(g.finished);
        assert_eq!(
            g.fail_reason.as_deref(),
            Some("導火線が尽きました（ミス3回）")
        );
    }

    #[test]
    fn final_turns_after_deck_empty() {
        let mut r = rng();
        let mut g = HanabiGame::new(&[10, 20], &mut r).unwrap();
        g.deck.clear();
        g.final_turns_left = Some(2);
        // 捨ててターンを回す（補充なしで final_turns_left が減る）
        g.hints = 0;
        let cur = g.current();
        assert!(g.discard(cur, 0).ok);
        assert_eq!(g.final_turns_left, Some(1));
        assert!(!g.finished);
        g.hints = 0;
        let cur = g.current();
        assert!(g.discard(cur, 0).ok);
        assert!(g.finished);
    }
}
