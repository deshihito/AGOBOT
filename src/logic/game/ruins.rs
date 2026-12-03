//! アゴ遺跡の秘宝の純ロジック（Discord 非依存）。元: core/game/ruins/ruins.py
//!
//! Incan Gold / Diamant 系チキンレース:
//! - カードを1枚めくる。宝石なら中にいる全員で等分し、端数は道に残る。
//! - 危険は同種2枚目でバースト: 中にいる全員、そのラウンドの所持宝石を全て失い、
//!   その危険カードはゲームから除かれる。
//! - 秘宝は道に置かれる。各ステップの公開後に全員が「進む/帰る」を同時選択:
//!   帰る人は所持宝石を確定し、道の端数を帰る人で等分。1人だけ帰った場合は
//!   道の秘宝も全て獲得する。
//! - 5ラウンド行い、確定宝石の合計が多い人の勝ち。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{HashMap, HashSet};

pub const TREASURES: [i32; 15] = [1, 2, 3, 4, 5, 5, 7, 7, 9, 11, 11, 13, 14, 15, 17];
pub const HAZARDS: [&str; 5] = ["落石", "毒蛇", "大蜘蛛", "炎", "ミイラ"];
pub const HAZARD_COPIES: usize = 3;
pub const ARTIFACT_VALUES: [i32; 5] = [5, 5, 8, 10, 12];
pub const TOTAL_ROUNDS: i32 = 5;

/// デッキのカード（Python版の ("treasure", 値) 等の tuple に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    Treasure(i32),
    Hazard(&'static str),
    Artifact(i32),
}

/// ラウンド終了の内訳（Python版の round_end dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundEnd {
    pub reason: String,
    /// 1始まりのラウンド番号。
    pub round: i32,
    /// バースト時に失った所持宝石（バースト時のみ）。
    pub lost: Option<HashMap<u64, i32>>,
    /// バーストした危険の種類（バースト時のみ）。
    pub hazard: Option<&'static str>,
}

/// `reveal` の戻り値（Python版のイベント dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevealEvent {
    Treasure {
        value: i32,
        share: i32,
        path_gems: i32,
    },
    Artifact {
        value: i32,
    },
    Hazard {
        value: &'static str,
        count: i32,
    },
    RoundEnd(RoundEnd),
}

/// `resolve_decisions` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveOutcome {
    Continue {
        leavers: Vec<u64>,
        /// 確定した宝石（秘宝ぶんを含む）。
        gained: HashMap<u64, i32>,
        /// 1人帰還で獲得した秘宝の値（獲得者のみ）。
        artifact_gains: HashMap<u64, Vec<i32>>,
        path_gems: i32,
    },
    RoundEnd(RoundEnd),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Decide,
    RoundEnd,
    Done,
}

/// カードは ("treasure", 値) / ("hazard", 種類) / ("artifact", 値)。
pub fn build_deck<R: Rng>(round_index: i32, rng: &mut R) -> Vec<Card> {
    let mut deck: Vec<Card> = TREASURES.iter().map(|&v| Card::Treasure(v)).collect();
    for h in HAZARDS {
        deck.extend(std::iter::repeat_n(Card::Hazard(h), HAZARD_COPIES));
    }
    deck.push(Card::Artifact(ARTIFACT_VALUES[round_index as usize]));
    deck.shuffle(rng);
    deck
}

pub struct RuinsGame {
    pub players: Vec<u64>,
    pub banked: HashMap<u64, i32>,
    pub removed_hazards: HashSet<&'static str>,
    pub round_index: i32,
    pub deck: Vec<Card>,
    pub in_ruin: HashSet<u64>,
    pub carrying: HashMap<u64, i32>,
    /// 道に残った端数。
    pub path_gems: i32,
    /// 道にある秘宝の値。
    pub path_artifacts: Vec<i32>,
    pub seen_hazards: HashMap<&'static str, i32>,
    /// これまで公開されたカード。
    pub path: Vec<Card>,
    /// uid -> 進む(true)/帰る(false)。
    pub decisions: HashMap<u64, bool>,
    pub phase: Phase,
    pub last_event: Option<RevealEvent>,
}

impl RuinsGame {
    pub fn new(players: &[u64]) -> Result<Self, String> {
        if players.len() < 3 {
            return Err("3人以上必要です".to_string());
        }
        Ok(Self {
            players: players.to_vec(),
            banked: players.iter().map(|&uid| (uid, 0)).collect(),
            removed_hazards: HashSet::new(),
            round_index: -1,
            deck: Vec::new(),
            in_ruin: HashSet::new(),
            carrying: HashMap::new(),
            path_gems: 0,
            path_artifacts: Vec::new(),
            seen_hazards: HashMap::new(),
            path: Vec::new(),
            decisions: HashMap::new(),
            phase: Phase::Done,
            last_event: None,
        })
    }

    pub fn game_finished(&self) -> bool {
        self.round_index >= TOTAL_ROUNDS
    }

    pub fn start_round<R: Rng>(&mut self, rng: &mut R) {
        self.round_index += 1;
        if self.game_finished() {
            self.phase = Phase::Done;
            return;
        }
        self.deck = build_deck(self.round_index, rng);
        // バーストで除かれた危険は次ラウンド以降も1枚欠けた状態にする
        for hazard in &self.removed_hazards {
            if let Some(i) = self.deck.iter().position(|c| *c == Card::Hazard(hazard)) {
                self.deck.remove(i);
            }
        }
        self.in_ruin = self.players.iter().cloned().collect();
        self.carrying = self.players.iter().map(|&uid| (uid, 0)).collect();
        self.path_gems = 0;
        self.path_artifacts = Vec::new();
        self.seen_hazards = HashMap::new();
        self.path = Vec::new();
        self.phase = Phase::Decide;
    }

    /// 次のカードを公開しイベントを返す。呼び出し前に全員帰還していないこと。
    pub fn reveal(&mut self) -> RevealEvent {
        if self.deck.is_empty() {
            let event = RevealEvent::RoundEnd(self.end_round("山札が尽きました"));
            self.last_event = Some(event.clone());
            return event;
        }
        let card = self.deck.pop().unwrap();
        self.path.push(card);
        let event = match card {
            Card::Treasure(value) => {
                let share = value / self.in_ruin.len() as i32;
                let rest = value % self.in_ruin.len() as i32;
                for uid in &self.in_ruin {
                    *self.carrying.get_mut(uid).unwrap() += share;
                }
                self.path_gems += rest;
                RevealEvent::Treasure {
                    value,
                    share,
                    path_gems: self.path_gems,
                }
            }
            Card::Artifact(value) => {
                self.path_artifacts.push(value);
                RevealEvent::Artifact { value }
            }
            Card::Hazard(value) => {
                let count = self.seen_hazards.entry(value).or_insert(0);
                *count += 1;
                if *count >= 2 {
                    let lost: HashMap<u64, i32> = self
                        .in_ruin
                        .iter()
                        .map(|uid| (*uid, self.carrying[uid]))
                        .collect();
                    for uid in &self.in_ruin {
                        self.carrying.insert(*uid, 0);
                    }
                    self.removed_hazards.insert(value);
                    let mut end =
                        self.end_round(&format!("危険「{value}」が2枚目！ バーストしました"));
                    end.lost = Some(lost);
                    end.hazard = Some(value);
                    let event = RevealEvent::RoundEnd(end);
                    self.last_event = Some(event.clone());
                    return event;
                }
                RevealEvent::Hazard { value, count: 1 }
            }
        };
        self.decisions = HashMap::new();
        self.phase = Phase::Decide;
        self.last_event = Some(event.clone());
        event
    }

    pub fn decide(&mut self, user_id: u64, go_further: bool) -> bool {
        if self.phase != Phase::Decide || !self.in_ruin.contains(&user_id) {
            return false;
        }
        self.decisions.insert(user_id, go_further);
        true
    }

    pub fn all_decided(&self) -> bool {
        self.in_ruin
            .iter()
            .all(|uid| self.decisions.contains_key(uid))
    }

    /// 未決定者は default_go（既定: 帰る=false）として同時選択を解決する。
    pub fn resolve_decisions(&mut self, default_go: bool) -> ResolveOutcome {
        let mut sorted: Vec<u64> = self.in_ruin.iter().cloned().collect();
        sorted.sort_unstable();
        let leavers: Vec<u64> = sorted
            .iter()
            .filter(|uid| !self.decisions.get(uid).copied().unwrap_or(default_go))
            .cloned()
            .collect();
        let mut gained: HashMap<u64, i32> = HashMap::new();
        let mut artifact_gains: HashMap<u64, Vec<i32>> = HashMap::new();
        if !leavers.is_empty() {
            let share = self.path_gems / leavers.len() as i32;
            let rest = self.path_gems % leavers.len() as i32;
            for uid in &leavers {
                let mut total = self.carrying[uid] + share;
                if leavers.len() == 1 && !self.path_artifacts.is_empty() {
                    total += self.path_artifacts.iter().sum::<i32>();
                    artifact_gains.insert(*uid, self.path_artifacts.clone());
                    self.path_artifacts.clear();
                }
                *self.banked.get_mut(uid).unwrap() += total;
                gained.insert(*uid, total);
                self.carrying.insert(*uid, 0);
                self.in_ruin.remove(uid);
            }
            self.path_gems = rest;
        }
        self.decisions = HashMap::new();
        if self.in_ruin.is_empty() {
            return ResolveOutcome::RoundEnd(self.end_round("全員が帰還しました"));
        }
        self.phase = Phase::Decide;
        ResolveOutcome::Continue {
            leavers,
            gained,
            artifact_gains,
            path_gems: self.path_gems,
        }
    }

    fn end_round(&mut self, reason: &str) -> RoundEnd {
        // 中に残っていた人の所持宝石は確定しない（バースト/全員帰還/山札切れ共通）
        for uid in &self.in_ruin {
            self.carrying.insert(*uid, 0);
        }
        self.in_ruin = HashSet::new();
        self.phase = Phase::RoundEnd;
        RoundEnd {
            reason: reason.to_string(),
            round: self.round_index + 1,
            lost: None,
            hazard: None,
        }
    }

    pub fn winners(&self) -> Vec<u64> {
        let best = *self.banked.values().max().unwrap();
        self.banked
            .iter()
            .filter(|(_, &v)| v == best)
            .map(|(uid, _)| *uid)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// デッキを固定してゲームを組み立てる（pop は末尾から引く）。
    fn game_with_deck(deck: Vec<Card>) -> RuinsGame {
        let mut g = RuinsGame::new(&[1, 2, 3]).unwrap();
        g.round_index = 0;
        g.deck = deck;
        g.in_ruin = [1, 2, 3].into_iter().collect();
        g.carrying = [(1, 0), (2, 0), (3, 0)].into_iter().collect();
        g.phase = Phase::Decide;
        g
    }

    #[test]
    fn deck_composition() {
        let mut rng = StdRng::seed_from_u64(42);
        let deck = build_deck(2, &mut rng);
        assert_eq!(deck.len(), 15 + 15 + 1);
        let treasures: i32 = deck
            .iter()
            .filter_map(|c| match c {
                Card::Treasure(v) => Some(*v),
                _ => None,
            })
            .sum();
        assert_eq!(treasures, 124);
        assert!(deck.contains(&Card::Artifact(8))); // ラウンド2(0始まり)の秘宝は8
        for h in HAZARDS {
            assert_eq!(
                deck.iter().filter(|c| **c == Card::Hazard(h)).count(),
                HAZARD_COPIES
            );
        }
    }

    #[test]
    fn new_requires_three_players() {
        assert!(RuinsGame::new(&[1, 2]).is_err());
    }

    #[test]
    fn treasure_splits_with_remainder_to_path() {
        // 3人で11の宝石 → 各3、端数2が道へ
        let mut g = game_with_deck(vec![Card::Treasure(11)]);
        let ev = g.reveal();
        assert_eq!(
            ev,
            RevealEvent::Treasure {
                value: 11,
                share: 3,
                path_gems: 2
            }
        );
        assert_eq!(g.carrying[&1], 3);
        assert_eq!(g.path_gems, 2);
    }

    #[test]
    fn second_same_hazard_bursts_and_removes() {
        let mut g = game_with_deck(vec![
            Card::Hazard("毒蛇"),
            Card::Hazard("毒蛇"),
            Card::Treasure(9),
        ]);
        g.reveal(); // 宝石9 → 各3
        assert_eq!(g.carrying[&1], 3);
        let ev = g.reveal(); // 毒蛇1枚目
        assert_eq!(
            ev,
            RevealEvent::Hazard {
                value: "毒蛇",
                count: 1
            }
        );
        let ev = g.reveal(); // 毒蛇2枚目 → バースト
        match ev {
            RevealEvent::RoundEnd(end) => {
                assert_eq!(end.hazard, Some("毒蛇"));
                assert_eq!(end.lost.unwrap()[&1], 3);
            }
            _ => panic!("expected round end"),
        }
        assert_eq!(g.carrying[&1], 0);
        assert!(g.removed_hazards.contains("毒蛇"));
        assert_eq!(g.phase, Phase::RoundEnd);
    }

    #[test]
    fn solo_leaver_takes_artifacts_and_path_gems() {
        let mut g = game_with_deck(vec![Card::Artifact(5), Card::Treasure(7)]);
        g.reveal(); // 宝石7 → 各2、端数1
        g.reveal(); // 秘宝5が道へ
        assert_eq!(g.path_artifacts, vec![5]);
        g.decide(1, false);
        g.decide(2, true);
        g.decide(3, true);
        assert!(g.all_decided());
        match g.resolve_decisions(false) {
            ResolveOutcome::Continue {
                leavers,
                gained,
                artifact_gains,
                path_gems,
            } => {
                assert_eq!(leavers, vec![1]);
                assert_eq!(gained[&1], 2 + 1 + 5); // 所持2 + 端数1 + 秘宝5
                assert_eq!(artifact_gains[&1], vec![5]);
                assert_eq!(path_gems, 0);
            }
            _ => panic!("expected continue"),
        }
        assert_eq!(g.banked[&1], 8);
    }

    #[test]
    fn multiple_leavers_split_path_gems_without_artifacts() {
        let mut g = game_with_deck(vec![Card::Artifact(10), Card::Treasure(8)]);
        g.reveal(); // 宝石8 → 各2、端数2
        g.reveal(); // 秘宝10
        g.decide(1, false);
        g.decide(2, false);
        g.decide(3, true);
        match g.resolve_decisions(false) {
            ResolveOutcome::Continue {
                leavers,
                gained,
                artifact_gains,
                path_gems,
            } => {
                assert_eq!(leavers, vec![1, 2]);
                assert_eq!(gained[&1], 3); // 所持2 + 端数分け前1
                assert_eq!(gained[&2], 3);
                assert!(artifact_gains.is_empty()); // 複数帰還では秘宝は残る
                assert_eq!(path_gems, 0);
                assert_eq!(g.path_artifacts, vec![10]);
            }
            _ => panic!("expected continue"),
        }
    }

    #[test]
    fn all_leave_ends_round_and_undecided_default_home() {
        let mut g = game_with_deck(vec![Card::Treasure(6)]);
        g.reveal(); // 各2
                    // 全員未決定 → 既定（帰る）で全員帰還しラウンド終了
        match g.resolve_decisions(false) {
            ResolveOutcome::Continue { .. } => panic!("expected round end"),
            ResolveOutcome::RoundEnd(end) => {
                assert_eq!(end.reason, "全員が帰還しました");
            }
        }
        assert_eq!(g.banked[&1], 2);
        assert_eq!(g.banked[&2], 2);
        // 進む意思表示をした人だけが残る場合は継続する
        let mut g2 = game_with_deck(vec![Card::Treasure(6)]);
        g2.reveal();
        g2.decide(1, true);
        match g2.resolve_decisions(false) {
            ResolveOutcome::Continue { leavers, .. } => {
                assert_eq!(leavers, vec![2, 3]);
            }
            ResolveOutcome::RoundEnd(_) => panic!("expected continue"),
        }
        assert_eq!(g2.banked[&1], 0);
    }

    #[test]
    fn removed_hazard_stays_one_short_next_round() {
        let mut rng = StdRng::seed_from_u64(9);
        let mut g = RuinsGame::new(&[1, 2, 3]).unwrap();
        g.removed_hazards.insert("炎");
        g.start_round(&mut rng);
        assert_eq!(
            g.deck.iter().filter(|c| **c == Card::Hazard("炎")).count(),
            HAZARD_COPIES - 1
        );
        assert_eq!(g.phase, Phase::Decide);
    }

    #[test]
    fn five_rounds_then_finished_and_winners() {
        let mut rng = StdRng::seed_from_u64(9);
        let mut g = RuinsGame::new(&[1, 2, 3]).unwrap();
        for _ in 0..TOTAL_ROUNDS {
            g.start_round(&mut rng);
            assert!(!g.game_finished());
        }
        g.start_round(&mut rng);
        assert!(g.game_finished());
        assert_eq!(g.phase, Phase::Done);
        g.banked.insert(2, 50);
        assert_eq!(g.winners(), vec![2]);
    }
}
