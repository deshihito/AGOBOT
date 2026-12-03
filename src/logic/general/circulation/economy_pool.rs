//! 損失還流プール＋国庫（経済系の共有カウンタ）。
//! 元: core/general/circulation/economy_pool.py
//!
//! ユーザーの経済的損失の 70% を採掘プール、30% を国庫へ還流する
//! （POOL_SHARE、端数は国庫側、合計は保存される）。採掘の支払いは
//! このプールから行い、国庫は週次還流（20%）と宝くじブースト
//! （閾値超過分の 50%）の出口を持つ。
//!
//! ここに置くのはメモリ上の状態と状態遷移だけ（Python 版の JSON 経路
//! と同じ計算）。JSON ファイル保存・バッチフラッシュ・Postgres
//! バックエンド（DB 経路・RPC・CAS）は対象外。
//!
//! Python 版との差分:
//! - `int(amount * POOL_SHARE)` 等の float 演算は f64 で再現する
//!   （金額が 2^53 を超える範囲では端数処理が Python とずれ得る）。
//! - maybe_weekly_release の「今日」は JST の日付（日数）で受ける。

use super::Json;

/// 還流の内訳: 損失のうち採掘プールへ行く割合（残りは国庫）。
/// ユーザー指示（2026-11-06）の 70/30。端数は国庫側に寄せる。
pub const POOL_SHARE: f64 = 0.7;

/// 週次還流で国庫から採掘プールへ移す割合。
pub const TREASURY_RELEASE_RATE: f64 = 0.20;

/// 週次還流の間隔（日）。前回還流日からこの日数が経過したら還流する。
pub const TREASURY_RELEASE_INTERVAL_DAYS: i64 = 7;

/// 宝くじブーストが発動する国庫残高の閾値。
pub const TREASURY_BOOST_THRESHOLD: i64 = 500_000;

/// 閾値の超過分のうち宝くじへ回す割合。
pub const TREASURY_BOOST_RATE: f64 = 0.50;

/// 保存フラッシュの間引き（保存自体は対象外だが定数は原本どおり残す）。
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

/// add_loss の内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LossBreakdown {
    pub pool: i64,
    pub treasury: i64,
}

/// pay_house の内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HouseBreakdown {
    pub paid: i64,
    pub pool: i64,
    pub treasury: i64,
}

/// プール＋国庫の状態（Python 版の state dict と 1:1）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EconomyPoolState {
    pub pool: i64,
    pub treasury: i64,
    pub total_recycled: i64,
    pub total_paid: i64,
    pub total_released: i64,
    pub total_boosted: i64,
    pub lottery_boost_pending: i64,
    pub total_house_paid: i64,
    /// 最終の週次還流日（"YYYY-MM-DD"）。Python 版どおり文字列で持つ。
    pub last_release_date: Option<String>,
}

impl EconomyPoolState {
    /// Python 版 `_clean_state`: 整数キー（bool は除く）は正の値だけを
    /// 取り込み、last_release_date は文字列だけを取り込む。
    pub fn clean(raw: &Json) -> Self {
        let mut state = EconomyPoolState::default();
        if raw.as_obj().is_none() {
            return state;
        }
        let take = |key: &str| -> i64 {
            match raw.get(key) {
                Some(Json::Int(n)) if *n > 0 => *n,
                _ => 0,
            }
        };
        state.pool = take("pool");
        state.treasury = take("treasury");
        state.total_recycled = take("total_recycled");
        state.total_paid = take("total_paid");
        state.total_released = take("total_released");
        state.total_boosted = take("total_boosted");
        state.lottery_boost_pending = take("lottery_boost_pending");
        state.total_house_paid = take("total_house_paid");
        if let Some(Json::Str(text)) = raw.get("last_release_date") {
            state.last_release_date = Some(text.clone());
        }
        state
    }

    pub fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("pool".to_string(), Json::Int(self.pool)),
            ("treasury".to_string(), Json::Int(self.treasury)),
            ("total_recycled".to_string(), Json::Int(self.total_recycled)),
            ("total_paid".to_string(), Json::Int(self.total_paid)),
            ("total_released".to_string(), Json::Int(self.total_released)),
            ("total_boosted".to_string(), Json::Int(self.total_boosted)),
            (
                "lottery_boost_pending".to_string(),
                Json::Int(self.lottery_boost_pending),
            ),
            (
                "total_house_paid".to_string(),
                Json::Int(self.total_house_paid),
            ),
            (
                "last_release_date".to_string(),
                match &self.last_release_date {
                    Some(text) => Json::Str(text.clone()),
                    None => Json::Null,
                },
            ),
        ])
    }
}

/// 採掘プールと国庫の残高（メモリ上の状態遷移のみ）。
#[derive(Debug, Clone, Default)]
pub struct EconomyPool {
    state: EconomyPoolState,
}

impl EconomyPool {
    pub fn new(state: EconomyPoolState) -> Self {
        EconomyPool { state }
    }

    pub fn from_json(raw: &Json) -> Self {
        EconomyPool::new(EconomyPoolState::clean(raw))
    }

    pub fn pool_balance(&self) -> i64 {
        self.state.pool
    }

    pub fn treasury_balance(&self) -> i64 {
        self.state.treasury
    }

    pub fn snapshot(&self) -> EconomyPoolState {
        self.state.clone()
    }

    /// 損失を還流する。プール分と国庫分に分けて加算し、内訳を返す。
    /// 0 以下は無視する。プール分＋国庫分は元の損失額と一致する
    /// （端数は国庫側）。
    pub fn add_loss(&mut self, amount: i64) -> LossBreakdown {
        if amount <= 0 {
            return LossBreakdown::default();
        }
        let pool_part = (amount as f64 * POOL_SHARE) as i64;
        let treasury_part = amount - pool_part;
        self.state.pool += pool_part;
        self.state.treasury += treasury_part;
        self.state.total_recycled += amount;
        LossBreakdown {
            pool: pool_part,
            treasury: treasury_part,
        }
    }

    /// プールから支払う。残高が不足する場合はある分だけ払い、実額を返す。
    pub fn pay(&mut self, amount: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let paid = amount.min(self.state.pool);
        if paid <= 0 {
            return 0;
        }
        self.state.pool -= paid;
        self.state.total_paid += paid;
        paid
    }

    /// 支払った分をプールへ戻す（受け手側の反映に失敗したとき用）。
    pub fn refund(&mut self, amount: i64) {
        if amount <= 0 {
            return;
        }
        self.state.pool += amount;
        self.state.total_paid = (self.state.total_paid - amount).max(0);
    }

    /// バンクロール（プール＋国庫）から支払い、内訳を返す。
    /// プールから先に引き、不足分を国庫から引く。残高が不足する場合は
    /// ある分だけ払う（双方とも負にならない）。
    pub fn pay_house(&mut self, amount: i64) -> HouseBreakdown {
        if amount <= 0 {
            return HouseBreakdown::default();
        }
        let pool_part = amount.min(self.state.pool);
        let treasury_part = (amount - pool_part).min(self.state.treasury);
        let paid = pool_part + treasury_part;
        if paid <= 0 {
            return HouseBreakdown::default();
        }
        self.state.pool -= pool_part;
        self.state.treasury -= treasury_part;
        self.state.total_house_paid += paid;
        HouseBreakdown {
            paid,
            pool: pool_part,
            treasury: treasury_part,
        }
    }

    /// pay_house で払った分を内訳どおりに戻す。
    /// Python 版は dict の値が数値化できないと何もしない。ここでは
    /// 型付きの引数で受けるため、負の分は 0 に倒す処理だけが残る。
    pub fn refund_house(&mut self, pool_part: i64, treasury_part: i64) {
        let pool_part = pool_part.max(0);
        let treasury_part = treasury_part.max(0);
        if pool_part <= 0 && treasury_part <= 0 {
            return;
        }
        self.state.pool += pool_part;
        self.state.treasury += treasury_part;
        self.state.total_house_paid =
            (self.state.total_house_paid - pool_part - treasury_part).max(0);
    }

    /// 週次還流: 前回から間隔が空いていれば国庫の 20% をプールへ移す。
    /// 戻り値は実際に移した額。初回呼び出しでは基準日だけを記録して
    /// 還流しない。`today` は JST の日付（1970-01-01 からの日数）。
    pub fn maybe_weekly_release(&mut self, today: i64) -> i64 {
        let last = self
            .state
            .last_release_date
            .as_deref()
            .and_then(super::parse_iso_date_days);
        let Some(last) = last else {
            self.state.last_release_date = Some(super::iso_date_string(today));
            return 0;
        };
        if today - last < TREASURY_RELEASE_INTERVAL_DAYS {
            return 0;
        }
        let treasury = self.state.treasury;
        let amount = (treasury as f64 * TREASURY_RELEASE_RATE) as i64;
        self.state.last_release_date = Some(super::iso_date_string(today));
        if amount > 0 {
            self.state.treasury = treasury - amount;
            self.state.pool += amount;
            self.state.total_released += amount;
        }
        amount
    }

    /// 宝くじブースト: 国庫が閾値を超えたら超過分の 50% を確保する。
    /// 確保した分は国庫から差し引いて lottery_boost_pending に積む。
    pub fn lottery_boost_amount(&mut self) -> i64 {
        let treasury = self.state.treasury;
        let excess = treasury - TREASURY_BOOST_THRESHOLD;
        if excess <= 0 {
            return 0;
        }
        let amount = (excess as f64 * TREASURY_BOOST_RATE) as i64;
        if amount <= 0 {
            return 0;
        }
        self.state.treasury = treasury - amount;
        self.state.lottery_boost_pending += amount;
        self.state.total_boosted += amount;
        amount
    }

    /// 確保済みの宝くじブーストを取り出す（取り出した分は消える）。
    pub fn take_lottery_boost(&mut self) -> i64 {
        let amount = self.state.lottery_boost_pending;
        if amount > 0 {
            self.state.lottery_boost_pending = 0;
        }
        amount
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::circulation::parse_json_str;

    fn pool_from(text: &str) -> EconomyPool {
        EconomyPool::from_json(&parse_json_str(text).expect("json"))
    }

    #[test]
    fn constants_match() {
        assert_eq!(POOL_SHARE, 0.7);
        assert_eq!(TREASURY_RELEASE_RATE, 0.20);
        assert_eq!(TREASURY_RELEASE_INTERVAL_DAYS, 7);
        assert_eq!(TREASURY_BOOST_THRESHOLD, 500_000);
        assert_eq!(TREASURY_BOOST_RATE, 0.50);
    }

    #[test]
    fn add_loss_split_oracle() {
        // Python 原本の実測: add_loss(101) -> pool 70 / treasury 31
        let mut pool = EconomyPool::default();
        assert_eq!(pool.add_loss(0), LossBreakdown::default());
        assert_eq!(pool.add_loss(-5), LossBreakdown::default());
        assert_eq!(
            pool.add_loss(101),
            LossBreakdown {
                pool: 70,
                treasury: 31
            }
        );
        assert_eq!(
            pool.add_loss(1000),
            LossBreakdown {
                pool: 700,
                treasury: 300
            }
        );
        let snap = pool.snapshot();
        assert_eq!(snap.pool, 770);
        assert_eq!(snap.treasury, 331);
        assert_eq!(snap.total_recycled, 1101);
    }

    #[test]
    fn pay_and_refund_oracle() {
        let mut pool = pool_from(r#"{"pool": 770, "treasury": 331, "total_recycled": 1101}"#);
        assert_eq!(pool.pay(200), 200);
        assert_eq!(pool.pay(0), 0);
        // 残高不足はある分だけ払う
        assert_eq!(pool.pay(100_000), 570);
        assert_eq!(pool.pool_balance(), 0);
        assert_eq!(pool.snapshot().total_paid, 770);
        pool.refund(50);
        assert_eq!(pool.pool_balance(), 50);
        assert_eq!(pool.snapshot().total_paid, 720);
        // total_paid は 0 未満にならない
        pool.refund(99_999);
        assert_eq!(pool.pool_balance(), 100_049);
        assert_eq!(pool.snapshot().total_paid, 0);
    }

    #[test]
    fn pay_house_oracle() {
        let mut pool = pool_from(r#"{"pool": 100049, "treasury": 331}"#);
        assert_eq!(
            pool.pay_house(300),
            HouseBreakdown {
                paid: 300,
                pool: 300,
                treasury: 0
            }
        );
        // プールで足りない分は国庫から
        assert_eq!(
            pool.pay_house(100_000),
            HouseBreakdown {
                paid: 100_000,
                pool: 99_749,
                treasury: 251
            }
        );
        let snap = pool.snapshot();
        assert_eq!(snap.pool, 0);
        assert_eq!(snap.treasury, 80);
        assert_eq!(snap.total_house_paid, 100_300);
        pool.refund_house(10, 5);
        let snap = pool.snapshot();
        assert_eq!(snap.pool, 10);
        assert_eq!(snap.treasury, 85);
        assert_eq!(snap.total_house_paid, 100_285);
        // 空の内訳は何もしない
        pool.refund_house(0, 0);
        assert_eq!(pool.snapshot(), snap);
        assert_eq!(pool.pay_house(0), HouseBreakdown::default());
        assert_eq!(pool.pay_house(-1), HouseBreakdown::default());
    }

    #[test]
    fn weekly_release_oracle() {
        let d = |text: &str| super::super::parse_iso_date_days(text).expect("date");
        let mut pool = pool_from(r#"{"pool": 100, "treasury": 1000}"#);
        // 初回は基準日だけ記録
        assert_eq!(pool.maybe_weekly_release(d("2026-01-05")), 0);
        assert_eq!(
            pool.snapshot().last_release_date.as_deref(),
            Some("2026-01-05")
        );
        // 6日後はまだ
        assert_eq!(pool.maybe_weekly_release(d("2026-01-11")), 0);
        assert_eq!(
            pool.snapshot().last_release_date.as_deref(),
            Some("2026-01-05")
        );
        // 7日後: 1000 の 20% = 200
        assert_eq!(pool.maybe_weekly_release(d("2026-01-12")), 200);
        let snap = pool.snapshot();
        assert_eq!(
            (snap.pool, snap.treasury, snap.total_released),
            (300, 800, 200)
        );
        // さらに7日後: 800 の 20% = 160
        assert_eq!(pool.maybe_weekly_release(d("2026-01-19")), 160);
        assert_eq!(pool.snapshot().total_released, 360);
    }

    #[test]
    fn weekly_release_odd_and_bad_date() {
        let d = |text: &str| super::super::parse_iso_date_days(text).expect("date");
        // 333 の 20% = 66（端数切り捨て）
        let mut pool = pool_from(r#"{"treasury": 333, "last_release_date": "2026-01-01"}"#);
        assert_eq!(pool.maybe_weekly_release(d("2026-01-20")), 66);
        assert_eq!(pool.snapshot().treasury, 267);
        // 壊れた日付は初回扱いで基準日を記録し直す
        let mut pool = pool_from(r#"{"treasury": 500, "last_release_date": "not-a-date"}"#);
        assert_eq!(pool.maybe_weekly_release(d("2026-01-20")), 0);
        assert_eq!(
            pool.snapshot().last_release_date.as_deref(),
            Some("2026-01-20")
        );
        assert_eq!(pool.snapshot().treasury, 500);
    }

    #[test]
    fn lottery_boost_oracle() {
        // 閾値ちょうど・1超えは int(超過分 * 0.5) が 0 なので動かない
        let mut pool = pool_from(r#"{"treasury": 500000}"#);
        assert_eq!(pool.lottery_boost_amount(), 0);
        let mut pool = pool_from(r#"{"treasury": 500001}"#);
        assert_eq!(pool.lottery_boost_amount(), 0);
        assert_eq!(pool.snapshot().treasury, 500_001);
        // 700001: 超過 200001 の 50% = 100000
        let mut pool = pool_from(r#"{"treasury": 700001}"#);
        assert_eq!(pool.lottery_boost_amount(), 100_000);
        let snap = pool.snapshot();
        assert_eq!(snap.treasury, 600_001);
        assert_eq!(snap.lottery_boost_pending, 100_000);
        assert_eq!(snap.total_boosted, 100_000);
        assert_eq!(pool.take_lottery_boost(), 100_000);
        assert_eq!(pool.take_lottery_boost(), 0);
    }

    #[test]
    fn clean_state_oracle() {
        // Python 原本の実測: 負値・bool・未知キーは落とす
        let state = EconomyPoolState::clean(
            &parse_json_str(
                r#"{"pool": 5, "treasury": -3, "total_paid": true, "pool2": 9, "last_release_date": 42, "total_recycled": 7}"#,
            )
            .expect("json"),
        );
        assert_eq!(state.pool, 5);
        assert_eq!(state.treasury, 0);
        assert_eq!(state.total_paid, 0);
        assert_eq!(state.total_recycled, 7);
        assert_eq!(state.last_release_date, None);
        // dict でなければ空
        let state = EconomyPoolState::clean(&parse_json_str("[1, 2]").expect("json"));
        assert_eq!(state, EconomyPoolState::default());
        // 文字列の日付は取り込む
        let state = EconomyPoolState::clean(
            &parse_json_str(r#"{"last_release_date": "2026-01-01"}"#).expect("json"),
        );
        assert_eq!(state.last_release_date.as_deref(), Some("2026-01-01"));
    }

    #[test]
    fn state_json_roundtrip() {
        let mut pool = EconomyPool::default();
        pool.add_loss(101);
        let json = pool.snapshot().to_json();
        assert_eq!(EconomyPoolState::clean(&json), pool.snapshot());
    }
}
