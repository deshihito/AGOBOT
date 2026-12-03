//! 抽選（giveaway）の抽選ロジックと状態遷移。元: core/game/giveaway/cog.py の draw と状態操作
//!
//! - 参加はトグル式（もう一度押すと取り消し）。参加費の支払い・返金は
//!   wallet 側の責務で、ここは「誰にいくら返金が要るか」の状態だけを持つ。
//! - 終了時に draw で当選者を決め、再抽選は前回の当選者を除いて引き直す。
//! - 永続化（KVStore）とタイマーは配線側の責務。時刻は epoch 秒で扱う。

use rand::Rng;

pub const NAMESPACE: &str = "giveaway";
pub const JOIN_PREFIX: &str = "giveaway:join:";
pub const MANAGE_PREFIX: &str = "giveaway:manage:";
pub const MAX_WINNERS: i64 = 20;
/// 最長 2 週間（分）。
pub const MAX_MINUTES: i64 = 60 * 24 * 14;
pub const MAX_COST: i64 = 100_000;
/// 終わった抽選は 1 週間だけ残す（再抽選用）。
pub const KEEP_FINISHED_SECONDS: i64 = 7 * 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiveawayStatus {
    Running,
    Ended,
    Cancelled,
}

impl GiveawayStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            GiveawayStatus::Running => "running",
            GiveawayStatus::Ended => "ended",
            GiveawayStatus::Cancelled => "cancelled",
        }
    }
}

/// 参加者から重複なく count 人を抽選する（Python版 draw）。
///
/// entrants は出現順に重複を取り除き、exclude を外したプールから引く。
pub fn draw(entrants: &[u64], count: usize, exclude: &[u64], rng: &mut impl Rng) -> Vec<u64> {
    let mut pool: Vec<u64> = Vec::new();
    for &uid in entrants {
        if !pool.contains(&uid) && !exclude.contains(&uid) {
            pool.push(uid);
        }
    }
    let k = count.min(pool.len());
    let indices = rand::seq::index::sample(rng, pool.len(), k);
    indices.iter().map(|i| pool[i]).collect()
}

/// 終了済みの抽選が保持期間を過ぎて破棄対象かどうか（Python版 resume の掃除）。
pub fn is_expired_finished(status: GiveawayStatus, ends_at: i64, now: i64) -> bool {
    status != GiveawayStatus::Running && now - ends_at > KEEP_FINISHED_SECONDS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Giveaway {
    pub guild_id: u64,
    pub channel_id: u64,
    pub host_id: u64,
    pub prize: String,
    /// 当選人数（Python版の winners フィールド）。
    pub winners_count: i64,
    pub ends_at: i64,
    pub role_id: Option<u64>,
    pub cost: i64,
    pub winner_dm_message: Option<String>,
    pub winner_dm_link: Option<String>,
    pub entrants: Vec<u64>,
    /// 参加費を支払い済みの参加者（返金対象の管理用）。
    pub paid: Vec<u64>,
    pub winner_ids: Vec<u64>,
    pub status: GiveawayStatus,
}

impl Giveaway {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        guild_id: u64,
        channel_id: u64,
        host_id: u64,
        prize: String,
        winners_count: i64,
        minutes: i64,
        role_id: Option<u64>,
        cost: i64,
        winner_dm_message: Option<String>,
        winner_dm_link: Option<String>,
        now: i64,
    ) -> Self {
        Self {
            guild_id,
            channel_id,
            host_id,
            prize,
            winners_count,
            ends_at: now + minutes * 60,
            role_id,
            cost,
            winner_dm_message,
            winner_dm_link,
            entrants: Vec::new(),
            paid: Vec::new(),
            winner_ids: Vec::new(),
            status: GiveawayStatus::Running,
        }
    }

    pub fn has_entrant(&self, user_id: u64) -> bool {
        self.entrants.contains(&user_id)
    }

    /// 参加を記録する（参加費の支払い自体は呼び出し側が先に済ませる）。
    pub fn add_entrant(&mut self, user_id: u64) {
        self.entrants.push(user_id);
        if self.cost > 0 {
            self.paid.push(user_id);
        }
    }

    /// 参加を取り消す。支払い済みなら返金が要るので true を返す
    /// （返金の実移動は呼び出し側。成功したら clear_paid を呼ぶ）。
    pub fn remove_entrant(&mut self, user_id: u64) -> bool {
        self.entrants.retain(|&uid| uid != user_id);
        self.cost > 0 && self.paid.contains(&user_id)
    }

    /// 返金が完了したユーザーを支払い済みリストから外す。
    pub fn clear_paid(&mut self, user_id: u64) {
        self.paid.retain(|&uid| uid != user_id);
    }

    /// 抽選して終了する。進行中でなければ false。
    pub fn finish(&mut self, now: i64, rng: &mut impl Rng) -> bool {
        if self.status != GiveawayStatus::Running {
            return false;
        }
        self.winner_ids = draw(&self.entrants, self.winners_count.max(0) as usize, &[], rng);
        self.status = GiveawayStatus::Ended;
        self.ends_at = self.ends_at.min(now);
        true
    }

    /// 前回の当選者を除いて、当選人数ぶん引き直す。
    /// 引き直せなければ空を返し、状態は変えない。
    pub fn reroll(&mut self, rng: &mut impl Rng) -> Vec<u64> {
        if self.status != GiveawayStatus::Ended {
            return Vec::new();
        }
        let new = draw(
            &self.entrants,
            self.winners_count.max(0) as usize,
            &self.winner_ids.clone(),
            rng,
        );
        if new.is_empty() {
            return Vec::new();
        }
        self.winner_ids = new.clone();
        new
    }

    /// 中止する。進行中でなければ false。
    /// 返金対象は paid の一覧（実返金は呼び出し側が clear_paid で消し込む）。
    pub fn cancel(&mut self, now: i64) -> bool {
        if self.status != GiveawayStatus::Running {
            return false;
        }
        self.status = GiveawayStatus::Cancelled;
        self.ends_at = self.ends_at.min(now);
        true
    }

    /// 管理できるのは主催者本人とサーバー管理権限のある人だけ。
    pub fn can_manage(&self, user_id: u64, has_manage_guild: bool) -> bool {
        user_id == self.host_id || has_manage_guild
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
    fn draw_dedupes_and_respects_count() {
        let mut r = rng();
        let winners = draw(&[1, 2, 2, 3, 3, 3], 2, &[], &mut r);
        assert_eq!(winners.len(), 2);
        assert_ne!(winners[0], winners[1]);
        // プールより多くは引けない
        let all = draw(&[1, 2], 20, &[], &mut r);
        assert_eq!(all.len(), 2);
        // 空プール
        assert!(draw(&[], 3, &[], &mut r).is_empty());
    }

    #[test]
    fn draw_excludes_previous_winners() {
        let mut r = rng();
        let winners = draw(&[1, 2, 3, 4], 4, &[1, 2], &mut r);
        let mut sorted = winners.clone();
        sorted.sort();
        assert_eq!(sorted, vec![3, 4]);
    }

    #[test]
    fn lifecycle_finish_and_reroll() {
        let mut r = rng();
        let mut g = Giveaway::new(
            10,
            20,
            99,
            "賞品".to_string(),
            2,
            60,
            None,
            0,
            None,
            None,
            1000,
        );
        assert_eq!(g.ends_at, 1000 + 3600);
        for uid in [1, 2, 3, 4, 5] {
            g.add_entrant(uid);
        }
        assert!(g.finish(2000, &mut r));
        assert_eq!(g.status, GiveawayStatus::Ended);
        assert_eq!(g.winner_ids.len(), 2);
        assert_eq!(g.ends_at, 2000);
        // 終了後は再度 finish できない
        assert!(!g.finish(3000, &mut r));
        // 再抽選は前回の当選者と重ならない
        let first = g.winner_ids.clone();
        let second = g.reroll(&mut r);
        assert_eq!(second.len(), 2);
        assert!(second.iter().all(|uid| !first.contains(uid)));
        // 中止は終了後にはできない
        assert!(!g.cancel(4000));
    }

    #[test]
    fn reroll_empty_when_no_candidates_left() {
        let mut r = rng();
        let mut g = Giveaway::new(1, 1, 1, "x".to_string(), 2, 10, None, 0, None, None, 0);
        g.add_entrant(7);
        g.add_entrant(8);
        assert!(g.finish(100, &mut r));
        assert_eq!(g.winner_ids.len(), 2);
        assert!(g.reroll(&mut r).is_empty());
        // 状態は変わらない
        assert_eq!(g.winner_ids.len(), 2);
    }

    #[test]
    fn entry_toggle_and_paid_tracking() {
        let mut g = Giveaway::new(1, 1, 1, "x".to_string(), 1, 10, None, 300, None, None, 0);
        g.add_entrant(5);
        assert!(g.has_entrant(5));
        assert_eq!(g.paid, vec![5]);
        // 取り消し: 返金が必要と分かる
        assert!(g.remove_entrant(5));
        assert!(!g.has_entrant(5));
        g.clear_paid(5);
        assert!(g.paid.is_empty());
        // 中止時は paid が返金対象として残る
        g.add_entrant(6);
        assert!(g.cancel(50));
        assert_eq!(g.status, GiveawayStatus::Cancelled);
        assert_eq!(g.paid, vec![6]);
    }

    #[test]
    fn free_giveaway_has_no_paid() {
        let mut g = Giveaway::new(1, 1, 1, "x".to_string(), 1, 10, None, 0, None, None, 0);
        g.add_entrant(5);
        assert!(g.paid.is_empty());
        assert!(!g.remove_entrant(5));
    }

    #[test]
    fn can_manage_rules() {
        let g = Giveaway::new(1, 1, 99, "x".to_string(), 1, 10, None, 0, None, None, 0);
        assert!(g.can_manage(99, false));
        assert!(g.can_manage(1, true));
        assert!(!g.can_manage(1, false));
    }

    #[test]
    fn expired_finished_boundary() {
        // 終了から1週間ちょうどは保持、過ぎたら破棄対象
        assert!(!is_expired_finished(
            GiveawayStatus::Ended,
            1000,
            1000 + KEEP_FINISHED_SECONDS
        ));
        assert!(is_expired_finished(
            GiveawayStatus::Ended,
            1000,
            1000 + KEEP_FINISHED_SECONDS + 1
        ));
        // 進行中は常に対象外
        assert!(!is_expired_finished(
            GiveawayStatus::Running,
            0,
            KEEP_FINISHED_SECONDS * 10
        ));
    }
}
