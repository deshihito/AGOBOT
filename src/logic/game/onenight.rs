//! ワンナイト人狼のロジック（Discord 非依存）。元: core/game/onenight/onenight.py
//!
//! 3〜6人・夜は1回だけの短縮版人狼。プレイヤー人数＋2枚のカードを使い、
//! 余った2枚は中央に置かれる。役職は 狼×2・占い・怪盗・村人（残り）。
//!
//! 夜の行動（解決順は 占い → 怪盗。占いは交換前の役職を見る）:
//! - 狼: 仲間の狼が分かる（1人だけなら中央のカード1枚を見られる）
//! - 占い: プレイヤー1人の役職を見るか、中央の2枚を見る
//! - 怪盗: プレイヤー1人と自分のカードを交換し、交換後の自分の役職を確認する
//!
//! 勝敗は「最終的なカード」で判定する。処刑は最多票（同票は全員処刑）。
//! プレイヤーの中に狼が1人もいない場合は「平和な夜」として村人陣営の勝ち。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const WOLF: &str = "人狼";
pub const SEER: &str = "占い師";
pub const ROBBER: &str = "怪盗";
pub const VILLAGER: &str = "村人";

/// 役職の説明文（Python版 ROLE_INFO）。
pub fn role_info(role: &str) -> Option<&'static str> {
    match role {
        WOLF => Some(
            "人狼陣営。仲間の人狼が分かります。正体がばれずに誰か村人側が処刑されれば勝ちです。",
        ),
        SEER => Some("村人陣営。プレイヤー1人の役職か、中央のカード2枚を見られます。"),
        ROBBER => Some(
            "村人陣営。プレイヤー1人と自分のカードを交換します。勝敗は交換後の役職で決まります。",
        ),
        VILLAGER => Some("村人陣営。特別な能力はありません。話し合いで人狼を見つけましょう。"),
        _ => None,
    }
}

pub const MIN_PLAYERS: usize = 3;
pub const MAX_PLAYERS: usize = 6;

pub fn build_deck<R: Rng>(player_count: usize, rng: &mut R) -> Result<Vec<&'static str>, String> {
    if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&player_count) {
        return Err("player_count out of range".to_string());
    }
    let mut deck = vec![WOLF, WOLF, SEER, ROBBER];
    deck.extend(std::iter::repeat_n(VILLAGER, player_count + 2 - 4));
    deck.shuffle(rng);
    Ok(deck)
}

/// 占いがのぞいた結果のメモ（表示用。Python版の tuple 表現に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeerView {
    Player(u64, &'static str),
    Center(Vec<&'static str>),
}

/// `result` の戻り値（Python版の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NightResult {
    pub executed: Vec<u64>,
    pub village_win: bool,
    pub winners: Vec<u64>,
    pub peaceful: bool,
}

#[derive(Debug, Clone)]
pub struct OneNightSession {
    pub players: Vec<u64>,
    /// 配られた当初の役職
    pub initial: HashMap<u64, &'static str>,
    /// 中央の2枚
    pub center: Vec<&'static str>,
    /// 最終的な役職（怪盗の交換を反映）
    pub final_roles: HashMap<u64, &'static str>,
    pub seer_views: HashMap<u64, SeerView>,
    pub robber_target: Option<u64>,
    pub robber_done: bool,
    /// voter_id -> target_id（投票順を保持）
    pub votes: Vec<(u64, u64)>,
}

impl OneNightSession {
    pub fn new<R: Rng>(player_ids: &[u64], rng: &mut R) -> Result<Self, String> {
        let deck = build_deck(player_ids.len(), rng)?;
        let initial: HashMap<u64, &'static str> = player_ids
            .iter()
            .enumerate()
            .map(|(i, &uid)| (uid, deck[i]))
            .collect();
        let center = deck[player_ids.len()..].to_vec();
        Ok(Self {
            players: player_ids.to_vec(),
            final_roles: initial.clone(),
            initial,
            center,
            seer_views: HashMap::new(),
            robber_target: None,
            robber_done: false,
            votes: Vec::new(),
        })
    }

    // ------------------------------------------------------------------ 夜
    /// 仲間の狼（当初の役職で判定）。
    pub fn wolf_partners(&self, user_id: u64) -> Vec<u64> {
        self.players
            .iter()
            .filter(|&&uid| uid != user_id && self.initial[&uid] == WOLF)
            .copied()
            .collect()
    }

    pub fn seer_view_player(&mut self, user_id: u64, target_id: u64) -> &'static str {
        let role = self.initial[&target_id];
        self.seer_views
            .insert(user_id, SeerView::Player(target_id, role));
        role
    }

    pub fn seer_view_center(&mut self, user_id: u64) -> Vec<&'static str> {
        let center = self.center.clone();
        self.seer_views
            .insert(user_id, SeerView::Center(center.clone()));
        center
    }

    pub fn set_robber_target(&mut self, user_id: u64, target_id: u64) {
        if self.initial.get(&user_id) == Some(&ROBBER) {
            self.robber_target = Some(target_id);
        }
    }

    /// 怪盗の交換を適用する（占いの結果は交換前のまま）。
    pub fn resolve_night(&mut self) {
        if self.robber_done {
            return;
        }
        self.robber_done = true;
        let robber = self
            .players
            .iter()
            .find(|&&uid| self.initial[&uid] == ROBBER)
            .copied();
        if let (Some(robber), Some(target)) = (robber, self.robber_target) {
            let a = self.final_roles[&robber];
            let b = self.final_roles[&target];
            self.final_roles.insert(robber, b);
            self.final_roles.insert(target, a);
        }
    }

    // ------------------------------------------------------------------ 投票と勝敗
    pub fn vote(&mut self, user_id: u64, target_id: u64) -> bool {
        if !self.players.contains(&user_id) || !self.players.contains(&target_id) {
            return false;
        }
        if self.votes.iter().any(|(voter, _)| *voter == user_id) {
            return false;
        }
        self.votes.push((user_id, target_id));
        true
    }

    /// 処刑される人（最多票。同票は全員処刑）。
    pub fn executed(&self) -> Vec<u64> {
        if self.votes.is_empty() {
            return Vec::new();
        }
        // 得票集計（初投票順を保持。Python版の dict 順序に相当）
        let mut counts: Vec<(u64, u32)> = Vec::new();
        for (_, target) in &self.votes {
            match counts.iter_mut().find(|(uid, _)| uid == target) {
                Some((_, n)) => *n += 1,
                None => counts.push((*target, 1)),
            }
        }
        let top = counts.iter().map(|(_, n)| *n).max().unwrap();
        counts
            .iter()
            .filter(|(_, n)| *n == top)
            .map(|(uid, _)| *uid)
            .collect()
    }

    pub fn result(&self) -> NightResult {
        let executed = self.executed();
        let wolves: Vec<u64> = self
            .players
            .iter()
            .filter(|&&uid| self.final_roles[&uid] == WOLF)
            .copied()
            .collect();
        let peaceful = wolves.is_empty();
        let village_win = if peaceful {
            true
        } else {
            executed.iter().any(|uid| wolves.contains(uid))
        };
        let winners = if village_win {
            self.players
                .iter()
                .filter(|&&uid| self.final_roles[&uid] != WOLF)
                .copied()
                .collect()
        } else {
            wolves.clone()
        };
        NightResult {
            executed,
            village_win,
            winners,
            peaceful,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn role_info_texts() {
        assert_eq!(
            role_info(WOLF),
            Some("人狼陣営。仲間の人狼が分かります。正体がばれずに誰か村人側が処刑されれば勝ちです。")
        );
        assert!(role_info(SEER).is_some());
        assert!(role_info(ROBBER).is_some());
        assert!(role_info(VILLAGER).is_some());
        assert_eq!(role_info("不明"), None);
    }

    #[test]
    fn deck_composition() {
        let mut rng = StdRng::seed_from_u64(5);
        // 3人: 5枚（狼2・占い1・怪盗1・村人1）
        let deck = build_deck(3, &mut rng).unwrap();
        assert_eq!(deck.len(), 5);
        assert_eq!(deck.iter().filter(|&&r| r == WOLF).count(), 2);
        assert_eq!(deck.iter().filter(|&&r| r == VILLAGER).count(), 1);
        // 6人: 8枚（村人4）
        let deck = build_deck(6, &mut rng).unwrap();
        assert_eq!(deck.len(), 8);
        assert_eq!(deck.iter().filter(|&&r| r == VILLAGER).count(), 4);
        // 範囲外
        assert!(build_deck(2, &mut rng).is_err());
        assert!(build_deck(7, &mut rng).is_err());
        assert_eq!(
            build_deck(2, &mut rng).unwrap_err(),
            "player_count out of range"
        );
    }

    /// 役職を固定したセッションを作る（initial/final を直接差し替える）。
    fn session_with_roles(roles: &[&'static str], center: Vec<&'static str>) -> OneNightSession {
        let players: Vec<u64> = (1..=roles.len() as u64).collect();
        let mut rng = StdRng::seed_from_u64(9);
        let mut s = OneNightSession::new(&players, &mut rng).unwrap();
        s.initial = players.iter().copied().zip(roles.iter().copied()).collect();
        s.final_roles = s.initial.clone();
        s.center = center;
        s
    }

    #[test]
    fn night_views_and_robber_swap() {
        // 1:狼 2:狼 3:占い 4:怪盗
        let mut s = session_with_roles(&[WOLF, WOLF, SEER, ROBBER], vec![VILLAGER, VILLAGER]);
        assert_eq!(s.wolf_partners(1), vec![2]);
        assert_eq!(s.wolf_partners(3), vec![1, 2]);
        // 占いは交換前の役職を見る
        assert_eq!(s.seer_view_player(3, 4), ROBBER);
        assert_eq!(s.seer_views[&3], SeerView::Player(4, ROBBER));
        assert_eq!(s.seer_view_center(3), vec![VILLAGER, VILLAGER]);
        // 怪盗でない人の set_robber_target は無効
        s.set_robber_target(1, 2);
        assert_eq!(s.robber_target, None);
        // 怪盗（4）が狼（1）と交換
        s.set_robber_target(4, 1);
        s.resolve_night();
        assert_eq!(s.final_roles[&4], WOLF);
        assert_eq!(s.final_roles[&1], ROBBER);
        // 占いのメモは交換前のまま
        assert_eq!(s.seer_views[&3], SeerView::Center(vec![VILLAGER, VILLAGER]));
        // 二重解決しない
        s.resolve_night();
        assert_eq!(s.final_roles[&4], WOLF);
    }

    #[test]
    fn vote_rules_and_execution() {
        let mut s = session_with_roles(&[WOLF, SEER, VILLAGER], vec![WOLF, ROBBER]);
        assert!(!s.vote(9, 1)); // 非参加者
        assert!(!s.vote(1, 9));
        assert!(s.vote(1, 2));
        assert!(!s.vote(1, 3)); // 二重投票不可
        assert!(s.vote(2, 1));
        assert!(s.vote(3, 1));
        assert_eq!(s.executed(), vec![1]);
        let r = s.result();
        assert!(r.village_win);
        assert!(!r.peaceful);
        assert_eq!(r.winners, vec![2, 3]);
    }

    #[test]
    fn tied_votes_execute_all_top() {
        let mut s = session_with_roles(&[WOLF, SEER, VILLAGER], vec![WOLF, ROBBER]);
        s.vote(1, 2);
        s.vote(2, 3);
        s.vote(3, 1);
        // 全員1票 → 全員処刑（同票は全員処刑）
        assert_eq!(s.executed(), vec![2, 3, 1]);
        // 狼（1）が処刑に含まれるので村の勝ち
        assert!(s.result().village_win);
    }

    #[test]
    fn peaceful_night_village_wins() {
        // プレイヤーに狼がいない（狼は両方とも中央）
        let mut s = session_with_roles(&[SEER, ROBBER, VILLAGER], vec![WOLF, WOLF]);
        s.vote(1, 2);
        s.vote(2, 2);
        s.vote(3, 2);
        let r = s.result();
        assert!(r.peaceful);
        assert!(r.village_win);
        assert_eq!(r.executed, vec![2]);
        assert_eq!(r.winners, vec![1, 2, 3]);
    }

    #[test]
    fn wolf_survives_wolves_win() {
        let mut s = session_with_roles(&[WOLF, SEER, VILLAGER], vec![WOLF, ROBBER]);
        s.vote(1, 3);
        s.vote(2, 3);
        s.vote(3, 3);
        let r = s.result();
        assert!(!r.village_win);
        assert_eq!(r.winners, vec![1]);
    }

    #[test]
    fn no_votes_no_execution() {
        let s = session_with_roles(&[WOLF, SEER, VILLAGER], vec![WOLF, ROBBER]);
        assert!(s.executed().is_empty());
        let r = s.result();
        // 狼がいて誰も処刑されなければ狼の勝ち
        assert!(!r.village_win);
        assert_eq!(r.winners, vec![1]);
    }
}
