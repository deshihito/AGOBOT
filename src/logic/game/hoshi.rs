//! 星か爆弾かの純ロジック（Discord 非依存）。元: core/game/hoshi/hoshi.py
//!
//! Skull 系ブラフ＆競りゲーム:
//! - 各自ディスク4枚（星3・爆弾1）を持つ。ラウンドでは順番に自分の前に
//!   1枚ずつ伏せて置いていく。置く代わりに「挑戦」を宣言すると競りが始まる。
//! - 競り: 宣言数（場の全ディスクからめくれる枚数）を +1 で競り上げ、パスで脱落。
//!   最高宣言者はまず自分の山から、次に他人の山を選んで上からめくる。
//! - 爆弾をめくったら失敗: 自分のディスクをランダムに1枚失う（全て失うと脱落）。
//!   宣言数ぶん全て星なら成功: 2回成功で勝利。
//! - v1簡略化: 失敗時の喪失ディスクは「相手が選ぶ」ではなくランダム。

use rand::Rng;
use std::collections::{HashMap, HashSet};

pub const FLOWER: &str = "star";
pub const BOMB: &str = "bomb";
pub const START_DISCS: i32 = 4;

/// 所有ディスク（伏せていない分）の内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscCount {
    pub star: i32,
    pub bomb: i32,
}

impl DiscCount {
    pub fn get(&self, kind: &str) -> i32 {
        if kind == FLOWER {
            self.star
        } else {
            self.bomb
        }
    }

    pub fn add(&mut self, kind: &str, delta: i32) {
        if kind == FLOWER {
            self.star += delta;
        } else {
            self.bomb += delta;
        }
    }

    pub fn total(&self) -> i32 {
        self.star + self.bomb
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Place,
    Bid,
    Reveal,
    Done,
}

/// `flip` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlipResult {
    pub ok: bool,
    pub kind: Option<&'static str>,
    pub done: bool,
    pub success: Option<bool>,
    /// 失敗時に失ったディスク。
    pub lost: Option<&'static str>,
    pub reason: Option<&'static str>,
}

impl FlipResult {
    fn ng() -> Self {
        Self {
            ok: false,
            kind: None,
            done: false,
            success: None,
            lost: None,
            reason: None,
        }
    }
}

pub struct HoshiGame {
    pub players: Vec<u64>,
    /// 所有ディスク（伏せていない分）の内訳。
    pub owned: HashMap<u64, DiscCount>,
    pub wins: HashMap<u64, i32>,
    pub eliminated: HashSet<u64>,
    pub phase: Phase,
    pub stacks: HashMap<u64, Vec<&'static str>>,
    pub turn_order: Vec<u64>,
    pub turn_pos: usize,
    pub bids: HashMap<u64, i32>,
    pub passed: HashSet<u64>,
    pub challenger: Option<u64>,
    pub bid_amount: i32,
    /// (持ち主, 種類)。
    pub flipped: Vec<(u64, &'static str)>,
    pub winner: Option<u64>,
    pub last_loser: Option<u64>,
}

impl HoshiGame {
    pub fn new(players: &[u64]) -> Result<Self, String> {
        if !(3..=6).contains(&players.len()) {
            return Err("3〜6人必要です".to_string());
        }
        let players = players.to_vec();
        let mut game = Self {
            owned: players
                .iter()
                .map(|&uid| (uid, DiscCount { star: 3, bomb: 1 }))
                .collect(),
            wins: players.iter().map(|&uid| (uid, 0)).collect(),
            eliminated: HashSet::new(),
            phase: Phase::Place,
            stacks: players.iter().map(|&uid| (uid, Vec::new())).collect(),
            turn_order: Vec::new(),
            turn_pos: 0,
            bids: HashMap::new(),
            passed: HashSet::new(),
            challenger: None,
            bid_amount: 0,
            flipped: Vec::new(),
            winner: None,
            last_loser: None,
            players: players.clone(),
        };
        game.start_round(players[0]);
        Ok(game)
    }

    fn alive(&self) -> Vec<u64> {
        self.players
            .iter()
            .filter(|uid| !self.eliminated.contains(uid))
            .cloned()
            .collect()
    }

    fn start_round(&mut self, starter: u64) {
        let alive = self.alive();
        let starter = if alive.contains(&starter) {
            starter
        } else {
            alive[0]
        };
        let idx = alive.iter().position(|&uid| uid == starter).unwrap();
        self.turn_order = alive[idx..]
            .iter()
            .chain(alive[..idx].iter())
            .cloned()
            .collect();
        self.turn_pos = 0;
        self.stacks = self.players.iter().map(|&uid| (uid, Vec::new())).collect();
        self.bids = HashMap::new();
        self.passed = HashSet::new();
        self.challenger = None;
        self.bid_amount = 0;
        self.flipped = Vec::new();
        self.phase = Phase::Place;
    }

    pub fn current(&self) -> Option<u64> {
        match self.phase {
            Phase::Place => Some(self.turn_order[self.turn_pos % self.turn_order.len()]),
            Phase::Bid => Some(self.bid_turn()),
            _ => self.challenger,
        }
    }

    pub fn total_on_table(&self) -> i32 {
        self.stacks.values().map(|s| s.len() as i32).sum()
    }

    pub fn place(&mut self, user_id: u64, kind: &'static str) -> bool {
        if self.phase != Phase::Place || self.current() != Some(user_id) {
            return false;
        }
        if kind != FLOWER && kind != BOMB {
            return false;
        }
        if self.owned[&user_id].get(kind) <= 0 {
            return false;
        }
        // 伏せた分は owned から差し引く（ラウンド終了時に戻る。喪失分は戻らない）
        self.owned.get_mut(&user_id).unwrap().add(kind, -1);
        self.stacks.get_mut(&user_id).unwrap().push(kind);
        self.turn_pos += 1;
        true
    }

    /// 配置の代わりに挑戦を宣言する（最低1枚は自分の山に必要）。
    pub fn challenge(&mut self, user_id: u64, amount: i32) -> bool {
        if self.phase != Phase::Place || self.current() != Some(user_id) {
            return false;
        }
        if self.stacks[&user_id].is_empty() {
            return false;
        }
        if !(1..=self.total_on_table()).contains(&amount) {
            return false;
        }
        self.phase = Phase::Bid;
        self.challenger = Some(user_id);
        self.bid_amount = amount;
        self.bids = [(user_id, amount)].into_iter().collect();
        self.passed = HashSet::new();
        true
    }

    fn bid_turn(&self) -> u64 {
        // challenger の次の人から時計回り
        let challenger = self.challenger.unwrap();
        let start = self
            .turn_order
            .iter()
            .position(|&uid| uid == challenger)
            .unwrap();
        for step in 1..=self.turn_order.len() {
            let uid = self.turn_order[(start + step) % self.turn_order.len()];
            if !self.passed.contains(&uid) && uid != challenger {
                return uid;
            }
        }
        challenger
    }

    pub fn raise_bid(&mut self, user_id: u64, amount: i32) -> bool {
        if self.phase != Phase::Bid || user_id != self.bid_turn() {
            return false;
        }
        if !(self.bid_amount < amount && amount <= self.total_on_table()) {
            return false;
        }
        self.bid_amount = amount;
        self.bids.insert(user_id, amount);
        self.challenger = Some(user_id);
        if amount >= self.total_on_table() {
            self.phase = Phase::Reveal;
        }
        true
    }

    pub fn pass_bid(&mut self, user_id: u64) -> bool {
        if self.phase != Phase::Bid || user_id != self.bid_turn() {
            return false;
        }
        self.passed.insert(user_id);
        let remaining = self
            .turn_order
            .iter()
            .any(|uid| !self.passed.contains(uid) && Some(*uid) != self.challenger);
        if !remaining {
            self.phase = Phase::Reveal;
        }
        true
    }

    /// 宣言者が target の山の上を1枚めくる。自分の山から先にめくる規則。
    pub fn flip<R: Rng>(&mut self, user_id: u64, target: u64, rng: &mut R) -> FlipResult {
        if self.phase != Phase::Reveal || self.challenger != Some(user_id) {
            return FlipResult::ng();
        }
        if !self.stacks[&user_id].is_empty() && target != user_id {
            return FlipResult {
                reason: Some("まず自分の山からめくってください"),
                ..FlipResult::ng()
            };
        }
        if !self.stacks.contains_key(&target) || self.stacks[&target].is_empty() {
            return FlipResult::ng();
        }
        let kind = self.stacks.get_mut(&target).unwrap().pop().unwrap();
        self.flipped.push((target, kind));
        if kind == BOMB {
            return self.fail(user_id, rng);
        }
        if self.flipped.iter().filter(|(_, k)| *k == FLOWER).count() as i32 >= self.bid_amount {
            return self.succeed(user_id);
        }
        FlipResult {
            ok: true,
            kind: Some(FLOWER),
            done: false,
            success: None,
            lost: None,
            reason: None,
        }
    }

    /// 所有＋伏せ分＋めくり済み分を含めた全ディスクからランダムに1枚を永久喪失させる。
    fn discard_random<R: Rng>(&mut self, user_id: u64, rng: &mut R) -> Option<&'static str> {
        let mut pool: Vec<&'static str> = Vec::new();
        for kind in [FLOWER, BOMB] {
            pool.extend(std::iter::repeat_n(
                kind,
                self.owned[&user_id].get(kind) as usize,
            ));
            pool.extend(std::iter::repeat_n(
                kind,
                self.stacks[&user_id].iter().filter(|&&k| k == kind).count(),
            ));
            pool.extend(std::iter::repeat_n(
                kind,
                self.flipped
                    .iter()
                    .filter(|(owner, k)| *owner == user_id && *k == kind)
                    .count(),
            ));
        }
        if pool.is_empty() {
            return None;
        }
        let lost = pool[rng.gen_range(0..pool.len())];
        // めくり済み→伏せ分→手持ちの順に実物を引く
        let flipped_idx = self
            .flipped
            .iter()
            .position(|(owner, k)| *owner == user_id && *k == lost);
        if let Some(i) = flipped_idx {
            self.flipped.remove(i);
        } else if self.stacks[&user_id].contains(&lost) {
            let stack = self.stacks.get_mut(&user_id).unwrap();
            let i = stack.iter().position(|&k| k == lost).unwrap();
            stack.remove(i);
        } else {
            self.owned.get_mut(&user_id).unwrap().add(lost, -1);
        }
        Some(lost)
    }

    fn return_stacks(&mut self) {
        for uid in self.players.clone() {
            let stack = std::mem::take(self.stacks.get_mut(&uid).unwrap());
            for kind in stack {
                self.owned.get_mut(&uid).unwrap().add(kind, 1);
            }
        }
        // めくられたディスクも持ち主に戻る（喪失分は discard_random で除去済み）
        for (owner, kind) in std::mem::take(&mut self.flipped) {
            self.owned.get_mut(&owner).unwrap().add(kind, 1);
        }
    }

    fn fail<R: Rng>(&mut self, challenger: u64, rng: &mut R) -> FlipResult {
        let lost = self.discard_random(challenger, rng);
        self.return_stacks();
        let total = self.owned[&challenger].total();
        self.last_loser = Some(challenger);
        if total <= 0 {
            self.eliminated.insert(challenger);
        }
        let alive = self.alive();
        if alive.len() == 1 {
            self.phase = Phase::Done;
            self.winner = Some(alive[0]);
        } else {
            // 次ラウンドは失敗者の次の生存者から（失敗者が残っていれば本人）
            let nxt = if self.eliminated.contains(&challenger) {
                alive[0]
            } else {
                challenger
            };
            self.start_round(nxt);
        }
        FlipResult {
            ok: true,
            kind: Some(BOMB),
            done: true,
            success: Some(false),
            lost,
            reason: None,
        }
    }

    fn succeed(&mut self, challenger: u64) -> FlipResult {
        *self.wins.get_mut(&challenger).unwrap() += 1;
        self.return_stacks();
        if self.wins[&challenger] >= 2 {
            self.phase = Phase::Done;
            self.winner = Some(challenger);
        } else {
            self.start_round(challenger);
        }
        FlipResult {
            ok: true,
            kind: Some(FLOWER),
            done: true,
            success: Some(true),
            lost: None,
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

    /// 全員が星を1枚ずつ置き、プレイヤー1が amount で挑戦する場面を作る。
    fn challenged_game(amount: i32) -> HoshiGame {
        let mut g = HoshiGame::new(&[1, 2, 3]).unwrap();
        assert!(g.place(1, FLOWER));
        assert!(g.place(2, FLOWER));
        assert!(g.place(3, FLOWER));
        assert_eq!(g.current(), Some(1));
        assert!(g.challenge(1, amount));
        g
    }

    #[test]
    fn new_validation_and_initial_state() {
        assert!(HoshiGame::new(&[1, 2]).is_err());
        assert!(HoshiGame::new(&[1, 2, 3, 4, 5, 6, 7]).is_err());
        let g = HoshiGame::new(&[1, 2, 3]).unwrap();
        assert_eq!(g.owned[&1].total(), START_DISCS);
        assert_eq!(g.owned[&1].star, 3);
        assert_eq!(g.owned[&1].bomb, 1);
        assert_eq!(g.current(), Some(1));
        assert_eq!(g.phase, Phase::Place);
    }

    #[test]
    fn place_consumes_owned_and_rotates_turn() {
        let mut g = HoshiGame::new(&[1, 2, 3]).unwrap();
        assert!(!g.place(2, FLOWER)); // 手番でない
        assert!(!g.place(1, "rock")); // 不正な種類
        assert!(g.place(1, BOMB));
        assert_eq!(g.owned[&1].bomb, 0);
        assert_eq!(g.stacks[&1], vec![BOMB]);
        assert_eq!(g.current(), Some(2));
        assert_eq!(g.total_on_table(), 1);
        assert!(g.place(2, FLOWER));
        assert_eq!(g.current(), Some(3));
        assert_eq!(g.total_on_table(), 2);
    }

    #[test]
    fn challenge_requires_own_stack_and_valid_amount() {
        let mut g = HoshiGame::new(&[1, 2, 3]).unwrap();
        assert!(!g.challenge(1, 1)); // 自分の山が空
        g.place(1, FLOWER);
        g.place(2, FLOWER);
        g.place(3, FLOWER);
        assert!(!g.challenge(1, 0));
        assert!(!g.challenge(1, 4)); // 場の枚数を超える
        assert!(g.challenge(1, 2));
        assert_eq!(g.phase, Phase::Bid);
        assert_eq!(g.current(), Some(2)); // challenger の次
    }

    #[test]
    fn bidding_raise_and_pass_flow() {
        let mut g = challenged_game(1);
        assert_eq!(g.current(), Some(2));
        assert!(!g.raise_bid(2, 1)); // 上げ幅不足
        assert!(g.raise_bid(2, 2));
        assert_eq!(g.challenger, Some(2));
        assert_eq!(g.current(), Some(3));
        assert!(g.pass_bid(3));
        assert_eq!(g.current(), Some(1));
        assert!(g.pass_bid(1));
        // 全員パス → reveal、宣言者は2
        assert_eq!(g.phase, Phase::Reveal);
        assert_eq!(g.current(), Some(2));
    }

    #[test]
    fn raise_to_table_total_goes_straight_to_reveal() {
        let mut g = challenged_game(1);
        assert!(g.raise_bid(2, 3));
        assert_eq!(g.phase, Phase::Reveal);
        assert_eq!(g.challenger, Some(2));
    }

    #[test]
    fn flip_must_start_from_own_stack_and_succeeds() {
        let mut r = rng();
        let mut g = challenged_game(1);
        g.pass_bid(2);
        g.pass_bid(3);
        assert_eq!(g.phase, Phase::Reveal);
        // 自分の山が残っているのに他人からめくるのは不可
        let res = g.flip(1, 2, &mut r);
        assert!(!res.ok);
        assert_eq!(res.reason, Some("まず自分の山からめくってください"));
        // 自分の星をめくる → 宣言数1に到達して成功
        let res = g.flip(1, 1, &mut r);
        assert!(res.ok);
        assert_eq!(res.success, Some(true));
        assert_eq!(g.wins[&1], 1);
        assert_eq!(g.phase, Phase::Place); // 次ラウンド開始
        assert_eq!(g.owned[&1].total(), START_DISCS); // ディスクは戻っている
    }

    #[test]
    fn flip_bomb_fails_and_loses_a_disc() {
        let mut r = rng();
        let mut g = HoshiGame::new(&[1, 2, 3]).unwrap();
        g.place(1, BOMB);
        g.place(2, FLOWER);
        g.place(3, FLOWER);
        assert!(g.challenge(1, 1));
        g.pass_bid(2);
        g.pass_bid(3);
        let res = g.flip(1, 1, &mut r);
        assert!(res.ok);
        assert_eq!(res.kind, Some(BOMB));
        assert_eq!(res.success, Some(false));
        assert!(res.lost.is_some());
        assert_eq!(g.owned[&1].total(), START_DISCS - 1);
        assert_eq!(g.last_loser, Some(1));
        assert_eq!(g.phase, Phase::Place);
    }

    #[test]
    fn two_successes_win_the_game() {
        let mut r = rng();
        let mut g = challenged_game(1);
        g.pass_bid(2);
        g.pass_bid(3);
        g.flip(1, 1, &mut r);
        assert_eq!(g.wins[&1], 1);
        // 2回目: 次ラウンドも同じ流れ（スターターは成功者の1）
        assert_eq!(g.current(), Some(1));
        g.place(1, FLOWER);
        g.place(2, FLOWER);
        g.place(3, FLOWER);
        assert!(g.challenge(1, 1));
        g.pass_bid(2);
        g.pass_bid(3);
        let res = g.flip(1, 1, &mut r);
        assert_eq!(res.success, Some(true));
        assert_eq!(g.phase, Phase::Done);
        assert_eq!(g.winner, Some(1));
    }

    #[test]
    fn losing_all_discs_eliminates() {
        let mut r = rng();
        // プレイヤー1の所有を爆弾1枚だけにして、爆弾で失敗 → 脱落させる
        let mut g = HoshiGame::new(&[1, 2, 3]).unwrap();
        g.owned.insert(1, DiscCount { star: 0, bomb: 1 });
        assert!(g.place(1, BOMB));
        assert!(g.place(2, FLOWER));
        assert!(g.place(3, FLOWER));
        assert!(g.challenge(1, 1));
        g.pass_bid(2);
        g.pass_bid(3);
        let res = g.flip(1, 1, &mut r);
        assert_eq!(res.success, Some(false));
        // 置いた爆弾がそのまま喪失 → 所有0で脱落
        assert_eq!(res.lost, Some(BOMB));
        assert!(g.eliminated.contains(&1));
        assert_eq!(g.phase, Phase::Place);
        assert_eq!(g.current(), Some(2)); // 次ラウンドは生存者の先頭から
    }
}
