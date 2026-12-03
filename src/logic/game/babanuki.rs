//! ババ抜きのゲームロジック。元: core/game/babanuki/cog.py のゲームロジック部分
//!
//! 同じ数字のペアを捨てていき、最後にジョーカーを持っていた人が負け。
//! - 2〜6人。カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。
//! - 配ったらペアを自動で捨てる。手番の人は、次の人（手札が残っている人）の
//!   手札から1枚引く。そろったら自動で捨てる。
//! - 画像描画・募集・代打ち・ランキング記録は配線側の責務で、ここには含めない。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const BOT_ID: u64 = 0;
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;
pub const JOKER: &str = "JOKER";
pub const SUITS: &str = "SHDC";
pub const RANKS: [&str; 13] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];

pub fn make_deck() -> Vec<String> {
    let mut deck: Vec<String> = SUITS
        .chars()
        .flat_map(|s| RANKS.iter().map(move |r| format!("{s}{r}")))
        .collect();
    deck.push(JOKER.to_string());
    deck
}

/// カードの数字部分（ジョーカーは "JOKER" そのもの）。
pub fn rank(card: &str) -> &str {
    if card == JOKER {
        JOKER
    } else {
        &card[1..]
    }
}

/// (残りの手札, 捨てたペアのリスト)。同じ数字は2枚ずつ捨てる。
pub fn discard_pairs(hand: &[String]) -> (Vec<String>, Vec<(String, String)>) {
    // rank ごとに元の並びでグループ化する（Python版の dict 挙動の再現）
    let mut by_rank: HashMap<String, Vec<String>> = HashMap::new();
    for c in hand {
        by_rank
            .entry(rank(c).to_string())
            .or_default()
            .push(c.clone());
    }
    let mut rest = Vec::new();
    let mut pairs = Vec::new();
    for c in hand {
        let group = by_rank.get_mut(rank(c)).unwrap();
        if !group.contains(c) {
            continue;
        }
        if rank(c) != JOKER && group.len() >= 2 {
            let a = group.remove(0);
            let b = group.remove(0);
            pairs.push((a, b));
        } else {
            let pos = group.iter().position(|x| x == c).unwrap();
            group.remove(pos);
            rest.push(c.clone());
        }
    }
    (rest, pairs)
}

/// 山札をシャッフルして順番に配る。(user_id, 手札) を参加順で返す。
pub fn deal<R: Rng>(player_ids: &[u64], rng: &mut R) -> Vec<(u64, Vec<String>)> {
    let mut deck = make_deck();
    deck.shuffle(rng);
    let mut hands: Vec<(u64, Vec<String>)> =
        player_ids.iter().map(|&uid| (uid, Vec::new())).collect();
    for (i, card) in deck.into_iter().enumerate() {
        hands[i % player_ids.len()].1.push(card);
    }
    hands
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Recruit,
    Playing,
    Done,
}

#[derive(Debug)]
pub struct BabanukiGame {
    pub channel_id: u64,
    pub guild_id: u64,
    pub host_id: u64,
    /// user_id（参加順＝手番の順。BOT_ID は Bot）
    pub players: Vec<u64>,
    pub hands: HashMap<u64, Vec<String>>,
    /// 手札がなくなった順
    pub finished: Vec<u64>,
    pub loser: Option<u64>,
    pub phase: Phase,
    pub turn_index: usize,
    /// この手番で引いたカード（受付後）
    pub drawn: Option<String>,
}

impl BabanukiGame {
    pub fn new(channel_id: u64, guild_id: u64, host_id: u64) -> Self {
        Self {
            channel_id,
            guild_id,
            host_id,
            players: Vec::new(),
            hands: HashMap::new(),
            finished: Vec::new(),
            loser: None,
            phase: Phase::Recruit,
            turn_index: 0,
            drawn: None,
        }
    }

    pub fn add_player(&mut self, user_id: u64) {
        if !self.players.contains(&user_id) {
            self.players.push(user_id);
        }
    }

    /// 手札が残っている人（参加順）。
    pub fn active(&self) -> Vec<u64> {
        self.players
            .iter()
            .cloned()
            .filter(|uid| self.hands.get(uid).map(|h| !h.is_empty()).unwrap_or(false))
            .collect()
    }

    /// 現在の手番の人。
    pub fn current(&self) -> Option<u64> {
        let order = &self.players;
        if order.is_empty() {
            return None;
        }
        for k in 0..order.len() {
            let uid = order[(self.turn_index + k) % order.len()];
            if self.hands.get(&uid).map(|h| !h.is_empty()).unwrap_or(false) {
                return Some(uid);
            }
        }
        None
    }

    /// uid が引く相手（次の、手札が残っている人）。
    pub fn target_of(&self, uid: u64) -> Option<u64> {
        let order = &self.players;
        let i = order.iter().position(|&x| x == uid)?;
        for k in 1..order.len() {
            let other = order[(i + k) % order.len()];
            if self
                .hands
                .get(&other)
                .map(|h| !h.is_empty())
                .unwrap_or(false)
            {
                return Some(other);
            }
        }
        None
    }

    pub fn start<R: Rng>(&mut self, rng: &mut R) {
        self.hands = deal(&self.players, rng).into_iter().collect();
        for uid in self.players.clone() {
            let hand = self.hands.get(&uid).cloned().unwrap_or_default();
            let (rest, _) = discard_pairs(&hand);
            self.hands.insert(uid, rest);
        }
        self.phase = Phase::Playing;
        self.check_done();
    }

    /// uid が相手の手札の position 番目（0始まり）を引く。(引いたカード, 捨てたペア) を返す。
    pub fn draw<R: Rng>(
        &mut self,
        uid: u64,
        position: usize,
        rng: &mut R,
    ) -> (String, Vec<(String, String)>) {
        let target = self.target_of(uid).expect("draw target must exist");
        let card = self.hands.get_mut(&target).unwrap().remove(position);
        self.hands.get_mut(&uid).unwrap().push(card.clone());
        let hand = self.hands.get(&uid).cloned().unwrap_or_default();
        let (rest, pairs) = discard_pairs(&hand);
        self.hands.insert(uid, rest);
        for p in [target, uid] {
            if self.hands.get(&p).map(|h| h.is_empty()).unwrap_or(false)
                && !self.finished.contains(&p)
            {
                self.finished.push(p);
            }
        }
        let idx = self.players.iter().position(|&x| x == uid).unwrap();
        self.turn_index = (idx + 1) % self.players.len();
        self.check_done();
        self.hands.get_mut(&uid).unwrap().shuffle(rng);
        (card, pairs)
    }

    fn check_done(&mut self) {
        for uid in self.players.clone() {
            if self.hands.get(&uid).map(|h| h.is_empty()).unwrap_or(true)
                && !self.finished.contains(&uid)
            {
                self.finished.push(uid);
            }
        }
        let active = self.active();
        if active.len() <= 1 {
            self.loser = active.first().cloned();
            self.phase = Phase::Done;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(3)
    }

    fn hand(cards: &[&str]) -> Vec<String> {
        cards.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn deck_is_53_with_joker() {
        let deck = make_deck();
        assert_eq!(deck.len(), 53);
        assert_eq!(deck.iter().filter(|c| *c == JOKER).count(), 1);
        assert_eq!(rank("S5"), "5");
        assert_eq!(rank("HK"), "K");
        assert_eq!(rank("D10"), "10");
        assert_eq!(rank(JOKER), JOKER);
    }

    #[test]
    fn discard_pairs_basic() {
        // 同じ数字2枚は捨て、残りは元の順
        let (rest, pairs) = discard_pairs(&hand(&["S5", "H9", "D5", "C2"]));
        assert_eq!(rest, hand(&["H9", "C2"]));
        assert_eq!(pairs, vec![("S5".to_string(), "D5".to_string())]);
    }

    #[test]
    fn discard_pairs_four_of_a_kind_and_joker() {
        let (rest, pairs) = discard_pairs(&hand(&["S7", "H7", "D7", "C7", "JOKER"]));
        assert_eq!(rest, hand(&["JOKER"]));
        assert_eq!(pairs.len(), 2);
        // 3枚の場合は1ペア捨てて1枚残る
        let (rest, pairs) = discard_pairs(&hand(&["S3", "H3", "D3"]));
        assert_eq!(rest, hand(&["D3"]));
        assert_eq!(pairs.len(), 1);
    }

    #[test]
    fn deal_covers_all_cards() {
        let mut r = rng();
        let hands = deal(&[1, 2, 3], &mut r);
        let total: usize = hands.iter().map(|(_, h)| h.len()).sum();
        assert_eq!(total, 53);
        let mut all: Vec<String> = hands.iter().flat_map(|(_, h)| h.clone()).collect();
        all.sort();
        let mut deck = make_deck();
        deck.sort();
        assert_eq!(all, deck);
        // 53枚を3人: 18,18,17
        let counts: Vec<usize> = hands.iter().map(|(_, h)| h.len()).collect();
        assert_eq!(counts, vec![18, 18, 17]);
    }

    #[test]
    fn start_discards_initial_pairs() {
        let mut r = rng();
        let mut g = BabanukiGame::new(1, 2, 10);
        g.add_player(10);
        g.add_player(20);
        g.start(&mut r);
        assert_eq!(g.phase, Phase::Playing);
        // 初期ペアは捨て済み: 各手札に同じ数字が2枚以上残っていない
        for uid in [10, 20] {
            let h = &g.hands[&uid];
            let mut ranks: Vec<&str> = h.iter().map(|c| rank(c)).collect();
            let n = ranks.len();
            ranks.sort();
            ranks.dedup();
            assert_eq!(ranks.len(), n, "hand of {uid} still has a pair: {h:?}");
        }
    }

    #[test]
    fn current_and_target_skip_empty_hands() {
        let mut g = BabanukiGame::new(1, 2, 10);
        for uid in [10, 20, 30] {
            g.add_player(uid);
        }
        g.hands = HashMap::from([(10, hand(&["S5"])), (20, vec![]), (30, hand(&["H9", "D2"]))]);
        g.phase = Phase::Playing;
        assert_eq!(g.current(), Some(10));
        assert_eq!(g.target_of(10), Some(30)); // 20は手札なしで飛ばす
        assert_eq!(g.target_of(30), Some(10));
        assert_eq!(g.active(), vec![10, 30]);
    }

    #[test]
    fn draw_moves_card_and_advances_turn() {
        let mut r = rng();
        let mut g = BabanukiGame::new(1, 2, 10);
        for uid in [10, 20, 30] {
            g.add_player(uid);
        }
        g.hands = HashMap::from([
            (10, hand(&["S5"])),
            (20, hand(&["H9"])),
            (30, hand(&["D2"])),
        ]);
        g.phase = Phase::Playing;
        let (card, pairs) = g.draw(10, 0, &mut r);
        assert_eq!(card, "H9");
        assert!(pairs.is_empty());
        assert!(g.hands[&20].is_empty());
        assert!(g.finished.contains(&20));
        // 手番は次の人（30）側へ進む: current は turn_index から手札ありを探す
        assert_eq!(g.current(), Some(30));
    }

    #[test]
    fn draw_completing_pair_discards_and_finishes_player() {
        let mut r = rng();
        let mut g = BabanukiGame::new(1, 2, 10);
        for uid in [10, 20] {
            g.add_player(uid);
        }
        g.hands = HashMap::from([(10, hand(&["S5"])), (20, hand(&["H5", "JOKER"]))]);
        g.phase = Phase::Playing;
        let (card, pairs) = g.draw(10, 0, &mut r);
        assert_eq!(card, "H5");
        assert_eq!(pairs, vec![("S5".to_string(), "H5".to_string())]);
        assert!(g.hands[&10].is_empty());
        assert!(g.finished.contains(&10));
        // 残り1人（ジョーカー持ち）が負け
        assert_eq!(g.phase, Phase::Done);
        assert_eq!(g.loser, Some(20));
    }

    #[test]
    fn full_game_simulation_terminates() {
        let mut r = rng();
        let mut g = BabanukiGame::new(1, 2, 10);
        for uid in [10, 20, 30, 40] {
            g.add_player(uid);
        }
        g.start(&mut r);
        let mut turns = 0;
        while g.phase == Phase::Playing && turns < 1000 {
            turns += 1;
            let uid = g.current().unwrap();
            let target = g.target_of(uid).unwrap();
            let n = g.hands[&target].len();
            g.draw(uid, (turns as usize) % n, &mut r);
        }
        assert_eq!(g.phase, Phase::Done);
        assert!(g.loser.is_some());
        assert_eq!(g.finished.len(), 3); // 4人中3人が上がり、1人が負け
    }
}
