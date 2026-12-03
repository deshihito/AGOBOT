//! 宝くじ（日次ラッフル）のラウンド・購入・抽選ロジック。元: core/game/lottery.py
//!
//! 分配ルール（Python版で定義として固定）:
//! - プールはチケット売上の集積＋前回からの繰越で構成する
//! - 抽選時にプールの 90% を賞金に充て、残り 10% はシンクとして消却する
//! - 賞金は当選者数に応じた配分率で分ける: 3人以上なら 50%/30%/20% 、
//!   2人なら 65%/35%、1人なら全額。当選者は重み付き抽選で重複なく選ぶ
//! - 各賞金は整数への切り捨てで、端数は次回プールへ繰り越す
//! - 購入がゼロだった回は抽選を行わず、プール全額を次回へ繰り越す
//!
//! JSON 保存は対象外で、ここは状態の型と遷移までを持つ。時刻は
//! epoch 秒（JST 変換は next_draw_time 内）で扱う。賞金のコイン実移動は
//! 呼び出し側が winners を見て行う。

use rand::Rng;
use std::collections::HashMap;

/// チケット1枚の価格（AGO）。
pub const TICKET_PRICE: i64 = 100;
/// 1人あたり・1回（1日）あたりの購入上限（枚）。
pub const MAX_TICKETS_PER_USER: i64 = 10;
/// 払戻率。プールのこの割合を賞金に充て、残りはシンクとして消却する。
pub const PAYOUT_RATE: f64 = 0.90;
/// 抽選時刻（JST の時。毎日この時刻に締め切る）。
pub const DRAW_HOUR: i64 = 21;
/// 保持する過去結果の件数。
pub const HISTORY_LIMIT: usize = 30;
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

const JST_OFFSET_SECONDS: i64 = 9 * 3600;
const DAY_SECONDS: i64 = 24 * 3600;

/// 当選者数ごとの賞金配分率（合計は必ず1.0）。
/// 候補者がこれより多い場合は3人分を使う。
pub fn prize_shares(winner_count: usize) -> &'static [f64] {
    match winner_count {
        1 => &[1.0],
        2 => &[0.65, 0.35],
        _ => &[0.5, 0.3, 0.2],
    }
}

/// after の次に来る抽選時刻（JST、その日の DRAW_HOUR、過ぎていれば翌日）を epoch 秒で返す。
pub fn next_draw_time(after: i64) -> i64 {
    let jst = after + JST_OFFSET_SECONDS;
    let day_start = jst.div_euclid(DAY_SECONDS) * DAY_SECONDS;
    let mut candidate = day_start + DRAW_HOUR * 3600 - JST_OFFSET_SECONDS;
    if candidate <= after {
        candidate += DAY_SECONDS;
    }
    candidate
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotteryRound {
    pub id: i64,
    pub pool: i64,
    pub tickets: HashMap<String, i64>,
    pub closes_at: i64,
    /// チケット売上ではない外部上乗せ（国庫ブースト）の累計。
    pub boost: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotteryWinner {
    pub user_id: String,
    pub tickets: i64,
    pub prize: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotteryResult {
    pub round_id: i64,
    pub drawn_at: i64,
    pub pool: i64,
    pub payout: i64,
    pub burned: i64,
    pub carryover: i64,
    pub boost: i64,
    pub winners: Vec<LotteryWinner>,
}

#[derive(Debug, Clone, Default)]
pub struct LotteryState {
    pub round: Option<LotteryRound>,
    pub history: Vec<LotteryResult>,
}

impl LotteryState {
    fn round_mut(&mut self, now: i64) -> &mut LotteryRound {
        if self.round.is_none() {
            self.round = Some(LotteryRound {
                id: 1,
                pool: 0,
                tickets: HashMap::new(),
                closes_at: next_draw_time(now),
                boost: 0,
            });
        }
        self.round.as_mut().unwrap()
    }

    /// 現行ラウンドのプールへ外部から上乗せする（国庫ブースト用）。
    /// 口数は増えない。0 以下は無視して 0 を返す。
    pub fn add_to_pool(&mut self, amount: i64, now: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let round = self.round_mut(now);
        round.pool += amount;
        round.boost += amount;
        round.pool
    }

    pub fn current_round(&mut self, now: i64) -> LotteryRound {
        self.round_mut(now).clone()
    }

    pub fn tickets_of(&mut self, user_id: &str, now: i64) -> i64 {
        self.round_mut(now)
            .tickets
            .get(user_id)
            .copied()
            .unwrap_or(0)
    }

    pub fn remaining_allowance(&mut self, user_id: &str, now: i64) -> i64 {
        (MAX_TICKETS_PER_USER - self.tickets_of(user_id, now)).max(0)
    }

    pub fn history(&self) -> &[LotteryResult] {
        &self.history
    }

    pub fn last_result(&self) -> Option<&LotteryResult> {
        self.history.last()
    }

    /// チケットを加える。購入上限を超える場合はエラー（状態は不変）。
    /// 戻り値は購入後のそのユーザーの総口数。
    pub fn add_tickets(&mut self, user_id: &str, count: i64, now: i64) -> Result<i64, String> {
        if count <= 0 {
            return Err("購入枚数は1枚以上で指定してください。".to_string());
        }
        let round = self.round_mut(now);
        let owned = round.tickets.get(user_id).copied().unwrap_or(0);
        if owned + count > MAX_TICKETS_PER_USER {
            return Err(format!(
                "チケットは1人{MAX_TICKETS_PER_USER}枚までです（現在 {owned} 枚購入済み）。"
            ));
        }
        round.tickets.insert(user_id.to_string(), owned + count);
        round.pool += TICKET_PRICE * count;
        Ok(owned + count)
    }

    /// 口数で重み付けし、重複なく当選者を選ぶ。
    pub fn pick_winners(
        tickets: &HashMap<String, i64>,
        count: usize,
        rng: &mut impl Rng,
    ) -> Vec<String> {
        let mut pool: HashMap<String, i64> = tickets
            .iter()
            .filter(|(_, &n)| n > 0)
            .map(|(uid, &n)| (uid.clone(), n))
            .collect();
        let mut sorted_keys: Vec<String> = pool.keys().cloned().collect();
        sorted_keys.sort();
        let mut winners = Vec::new();
        for _ in 0..count.min(pool.len()) {
            let total: i64 = pool.values().sum();
            let pick = rng.gen::<f64>() * total as f64;
            let mut cumulative = 0.0f64;
            let mut chosen: Option<String> = None;
            for uid in &sorted_keys {
                if let Some(&n) = pool.get(uid) {
                    cumulative += n as f64;
                    if pick < cumulative {
                        chosen = Some(uid.clone());
                        break;
                    }
                }
            }
            let chosen = chosen.unwrap_or_else(|| sorted_keys.last().unwrap().clone());
            winners.push(chosen.clone());
            pool.remove(&chosen);
        }
        winners
    }

    /// 締切を過ぎていれば現行ラウンドを確定し、結果を返す。締切前なら None。
    /// 未抽選分（購入ゼロの回）はプール全額を次回へ繰り越す。
    pub fn settle_if_due(&mut self, now: i64, rng: &mut impl Rng) -> Option<LotteryResult> {
        let current = self.round_mut(now).clone();
        if now < current.closes_at {
            return None;
        }
        let pool = current.pool;
        let total: i64 = current.tickets.values().sum();
        let result = if total <= 0 {
            LotteryResult {
                round_id: current.id,
                drawn_at: now,
                pool,
                payout: 0,
                burned: 0,
                carryover: pool,
                boost: current.boost,
                winners: Vec::new(),
            }
        } else {
            let payout_total = (pool as f64 * PAYOUT_RATE) as i64;
            let burned = pool - payout_total;
            let holders = current.tickets.len();
            let shares = prize_shares(holders.min(3));
            let winner_ids = Self::pick_winners(&current.tickets, shares.len(), rng);
            let mut winners = Vec::new();
            let mut paid = 0i64;
            for (index, uid) in winner_ids.iter().enumerate() {
                let prize = (payout_total as f64 * shares[index]) as i64;
                paid += prize;
                winners.push(LotteryWinner {
                    user_id: uid.clone(),
                    tickets: current.tickets.get(uid).copied().unwrap_or(0),
                    prize,
                });
            }
            LotteryResult {
                round_id: current.id,
                drawn_at: now,
                pool,
                payout: paid,
                burned,
                carryover: payout_total - paid,
                boost: current.boost,
                winners,
            }
        };
        self.history.push(result.clone());
        let overflow = self.history.len().saturating_sub(HISTORY_LIMIT);
        if overflow > 0 {
            self.history.drain(..overflow);
        }
        self.round = Some(LotteryRound {
            id: current.id + 1,
            pool: result.carryover,
            tickets: HashMap::new(),
            closes_at: next_draw_time(now),
            boost: 0,
        });
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(123)
    }

    /// 2026-12-04 12:00 JST の epoch 秒。
    const T0: i64 = 1796353200; // 2026-12-04 12:00 JST (03:00 UTC)

    #[test]
    fn next_draw_time_oracle() {
        // Python原本の実測: 2026-12-04 20:59 JST → 同日 21:00、21:00 ちょうど → 翌日 21:00
        let at_2059 = T0 + 8 * 3600 + 59 * 60; // 20:59 JST
        let at_2100 = T0 + 9 * 3600; // 21:00 JST
        assert_eq!(next_draw_time(at_2059), at_2100);
        assert_eq!(next_draw_time(at_2100), at_2100 + DAY_SECONDS);
        // 深夜 0:30 JST → その日の 21:00
        let at_0030 = T0 - 11 * 3600 - 30 * 60; // 00:30 JST
        assert_eq!(next_draw_time(at_0030), at_2100);
    }

    #[test]
    fn purchase_flow_and_limits() {
        let mut state = LotteryState::default();
        assert_eq!(state.add_tickets("u1", 4, T0), Ok(4));
        assert_eq!(state.add_tickets("u1", 6, T0), Ok(10));
        assert_eq!(state.remaining_allowance("u1", T0), 0);
        assert_eq!(
            state.add_tickets("u1", 1, T0),
            Err("チケットは1人10枚までです（現在 10 枚購入済み）。".to_string())
        );
        assert_eq!(
            state.add_tickets("u2", 0, T0),
            Err("購入枚数は1枚以上で指定してください。".to_string())
        );
        // プールは売上分だけ積み上がる（失敗した購入は不変）
        assert_eq!(state.current_round(T0).pool, TICKET_PRICE * 10);
        assert_eq!(state.tickets_of("u2", T0), 0);
    }

    #[test]
    fn boost_adds_pool_without_tickets() {
        let mut state = LotteryState::default();
        assert_eq!(state.add_to_pool(0, T0), 0);
        assert_eq!(state.add_to_pool(-50, T0), 0);
        assert_eq!(state.add_to_pool(1000, T0), 1000);
        let round = state.current_round(T0);
        assert_eq!(round.pool, 1000);
        assert_eq!(round.boost, 1000);
        assert!(round.tickets.is_empty());
    }

    #[test]
    fn settle_before_due_is_none() {
        let mut state = LotteryState::default();
        let mut r = rng();
        state.add_tickets("u1", 1, T0).unwrap();
        assert!(state.settle_if_due(T0, &mut r).is_none());
    }

    #[test]
    fn settle_no_tickets_carries_all() {
        let mut state = LotteryState::default();
        let mut r = rng();
        state.add_to_pool(500, T0);
        let closes = state.current_round(T0).closes_at;
        let result = state.settle_if_due(closes, &mut r).unwrap();
        assert_eq!(result.payout, 0);
        assert_eq!(result.burned, 0);
        assert_eq!(result.carryover, 500);
        assert!(result.winners.is_empty());
        // 次ラウンドは繰越で始まる
        let next = state.current_round(closes);
        assert_eq!(next.id, 2);
        assert_eq!(next.pool, 500);
        assert_eq!(next.boost, 0);
        assert_eq!(state.history().len(), 1);
        assert_eq!(state.last_result().unwrap().round_id, 1);
    }

    #[test]
    fn settle_single_holder_gets_all_payout() {
        let mut state = LotteryState::default();
        let mut r = rng();
        state.add_tickets("solo", 10, T0).unwrap(); // pool 1000
        let closes = state.current_round(T0).closes_at;
        let result = state.settle_if_due(closes, &mut r).unwrap();
        // 払戻 900 を1人が全額。焼却 100、繰越 0
        assert_eq!(result.winners.len(), 1);
        assert_eq!(result.winners[0].user_id, "solo");
        assert_eq!(result.winners[0].prize, 900);
        assert_eq!(result.winners[0].tickets, 10);
        assert_eq!(result.payout, 900);
        assert_eq!(result.burned, 100);
        assert_eq!(result.carryover, 0);
    }

    #[test]
    fn settle_three_holders_shares_and_remainder() {
        let mut state = LotteryState::default();
        let mut r = rng();
        // 3人で pool を 1001 にする（売上1000＋ブースト1）
        state.add_tickets("a", 4, T0).unwrap();
        state.add_tickets("b", 3, T0).unwrap();
        state.add_tickets("c", 3, T0).unwrap();
        state.add_to_pool(1, T0);
        let closes = state.current_round(T0).closes_at;
        let result = state.settle_if_due(closes, &mut r).unwrap();
        // payout_total = int(1001 * 0.9) = 900、配分 450/270/180、端数なし
        assert_eq!(result.winners.len(), 3);
        let prizes: Vec<i64> = result.winners.iter().map(|w| w.prize).collect();
        assert_eq!(prizes, vec![450, 270, 180]);
        assert_eq!(result.payout, 900);
        assert_eq!(result.burned, 101);
        assert_eq!(result.carryover, 0);
        // 当選者は重複なし
        let mut ids: Vec<&str> = result.winners.iter().map(|w| w.user_id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn settle_two_holders_shares() {
        assert_eq!(prize_shares(2), &[0.65, 0.35]);
        assert_eq!(prize_shares(1), &[1.0]);
        assert_eq!(prize_shares(9), &[0.5, 0.3, 0.2]);
        let mut state = LotteryState::default();
        let mut r = rng();
        state.add_tickets("a", 5, T0).unwrap();
        state.add_tickets("b", 5, T0).unwrap();
        let closes = state.current_round(T0).closes_at;
        let result = state.settle_if_due(closes, &mut r).unwrap();
        // pool 1000 → 払戻 900 → 585/315
        let prizes: Vec<i64> = result.winners.iter().map(|w| w.prize).collect();
        assert_eq!(prizes, vec![585, 315]);
    }

    #[test]
    fn pick_winners_weighted_no_duplicates() {
        let mut tickets = HashMap::new();
        tickets.insert("a".to_string(), 1);
        tickets.insert("b".to_string(), 3);
        tickets.insert("c".to_string(), 6);
        tickets.insert("zero".to_string(), 0);
        let mut r = rng();
        let winners = LotteryState::pick_winners(&tickets, 3, &mut r);
        assert_eq!(winners.len(), 3);
        let mut sorted = winners.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 3);
        assert!(!winners.contains(&"zero".to_string()));
        // 候補より多くは選ばない
        let winners = LotteryState::pick_winners(&tickets, 10, &mut r);
        assert_eq!(winners.len(), 3);
    }

    #[test]
    fn history_is_capped() {
        let mut state = LotteryState::default();
        let mut r = rng();
        let mut now = T0;
        for _ in 0..(HISTORY_LIMIT + 5) {
            let closes = state.current_round(now).closes_at;
            state.settle_if_due(closes, &mut r).unwrap();
            now = closes;
        }
        assert_eq!(state.history().len(), HISTORY_LIMIT);
        assert_eq!(
            state.last_result().unwrap().round_id,
            (HISTORY_LIMIT + 5) as i64
        );
    }
}
