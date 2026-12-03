//! 採掘（mining）のセッション・クールダウン・産出抽選ロジック。元: core/game/mining.py
//!
//! 原典準拠の形:
//! - パネル（セッション）を開くと、そのセッションで掘れる回数が
//!   1〜20 回の抽選で決まる。セッション開始のクールダウンは60秒
//! - 1掘りの産出はコイン 10〜500（基本額の抽選）。20% で失敗して0
//! - 10% で「大量採掘」が発動し、プール残高の 1〜10% が上乗せされる
//! - 支払いはプール残高の範囲内まで（呼び出し側がプールから払う）
//! - E-15: 掘り同士の最小間隔 3 秒より速く掘った分の不足は、
//!   セッション終了後のクールダウンへ加算される
//!
//! JSON 保存は対象外で、ここは状態の型と遷移・抽選までを持つ。
//! 時刻は epoch 秒（f64、JST 変換は不要な絶対時刻）で扱う。

use rand::Rng;
use std::collections::HashMap;

/// セッション開始のクールダウン（秒）。
pub const COOLDOWN_SECONDS: f64 = 60.0;
/// 掘り同士の最小間隔（秒、E-15）。
pub const MIN_DIG_INTERVAL_SECONDS: f64 = 3.0;
/// 1セッションで掘れる回数の抽選範囲。
pub const SESSION_MIN_DIGS: i64 = 1;
pub const SESSION_MAX_DIGS: i64 = 20;
/// 1掘りの基本産出（コイン）。
pub const BASE_MIN_COINS: i64 = 10;
pub const BASE_MAX_COINS: i64 = 500;
/// 失敗率（20% で産出0）。
pub const FAIL_RATE: f64 = 0.20;
/// 大量採掘の発動率。
pub const JACKPOT_RATE: f64 = 0.10;
/// 大量採掘の上乗せ（プール残高に対する割合）。
pub const JACKPOT_POOL_MIN_RATE: f64 = 0.01;
pub const JACKPOT_POOL_MAX_RATE: f64 = 0.10;
/// 大量採掘の上乗せの絶対上限。
pub const JACKPOT_CAP_COINS: i64 = 10_000;
/// 直下掘り（特殊ダイス）: 大量採掘 +確率・量、失敗率は大きく上がる。
pub const DIRECT_FAIL_RATE: f64 = 0.90;
pub const DIRECT_JACKPOT_RATE: f64 = 0.15;
pub const DIRECT_JACKPOT_MULTIPLIER: f64 = 1.5;
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

#[derive(Debug, Clone, PartialEq)]
pub struct MiningUser {
    /// セッション開始時刻。
    pub last: Option<f64>,
    pub session_left: i64,
    pub direct: bool,
    /// 直前の掘り時刻（E-15 の間隔計測用）。
    pub last_dig: Option<f64>,
    /// 間隔不足分の累計（解禁時刻へ加算）。
    pub session_debt: f64,
    /// 掘り切り時点で確定した解禁時刻。
    pub ready_at: Option<f64>,
}

impl Default for MiningUser {
    fn default() -> Self {
        Self {
            last: None,
            session_left: 0,
            direct: false,
            last_dig: None,
            session_debt: 0.0,
            ready_at: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MiningStatus {
    pub cooldown_remaining: f64,
    pub session_left: i64,
    pub session_max: i64,
    pub direct: bool,
}

/// 1掘り分の産出抽選の結果。
#[derive(Debug, Clone, PartialEq)]
pub struct RollResult {
    /// 実際に支払える額（プール残高で clamp 済み）。
    pub coins: i64,
    /// clamp 前の要求額。
    pub requested: i64,
    /// 基本額（失敗時は0）。
    pub base: i64,
    pub failed: bool,
    pub jackpot: bool,
    /// 大量採掘の上乗せ額。
    pub extra: i64,
    pub direct: bool,
}

/// dig の結果。巻き戻し用の dig 前スナップショットを含む。
#[derive(Debug, Clone, PartialEq)]
pub struct DigResult {
    pub roll: RollResult,
    pub session_left: i64,
    pub user_before: MiningUser,
    /// この dig が加えた間隔不足分。
    pub interval_debt: f64,
    pub last_dig_after: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MiningState {
    pub users: HashMap<String, MiningUser>,
}

impl MiningState {
    fn user_mut(&mut self, user_id: &str) -> &mut MiningUser {
        self.users.entry(user_id.to_string()).or_default()
    }

    fn cooldown_remaining(user: &MiningUser, now: f64) -> f64 {
        let mut remaining = 0.0f64;
        if let Some(last) = user.last {
            remaining = (COOLDOWN_SECONDS - (now - last)).max(0.0);
        }
        if let Some(ready_at) = user.ready_at {
            remaining = remaining.max(ready_at - now).max(0.0);
        }
        remaining
    }

    /// 表示用: クールダウン残りと、進行中セッションの残り回数。
    pub fn status(&mut self, user_id: &str, now: f64) -> MiningStatus {
        let user = self.user_mut(user_id);
        MiningStatus {
            cooldown_remaining: Self::cooldown_remaining(user, now),
            session_left: user.session_left,
            session_max: SESSION_MAX_DIGS,
            direct: user.direct,
        }
    }

    /// セッションを開始し、掘れる回数を返す。
    ///
    /// 既にセッションが残っていれば、その残り回数をそのまま返す
    /// （振り直さない）。クールダウン中はエラー（状態は不変）。
    pub fn start_session(
        &mut self,
        user_id: &str,
        now: f64,
        direct: bool,
        rng: &mut impl Rng,
    ) -> Result<i64, String> {
        let user = self.user_mut(user_id);
        if user.session_left > 0 {
            return Ok(user.session_left);
        }
        let remaining = Self::cooldown_remaining(user, now);
        if remaining > 0.0 {
            let seconds = remaining as i64 + if remaining.fract() != 0.0 { 1 } else { 0 };
            return Err(format!("クールタイム中です。あと約{seconds}秒で掘れます。"));
        }
        let digs = rng.gen_range(SESSION_MIN_DIGS..=SESSION_MAX_DIGS);
        user.last = Some(now);
        user.session_left = digs;
        user.direct = direct;
        user.last_dig = None;
        user.session_debt = 0.0;
        user.ready_at = None;
        Ok(digs)
    }

    /// 1掘り分の産出を抽選する（状態は変えない）。
    ///
    /// 原典の順序どおり: 基本額を抽選し、失敗なら基本額は0。
    /// 大量採掘は独立に抽選し、発動すればプール残高の割合が
    /// 基本額とは別に上乗せされる（失敗した掘りでも発動する）。
    /// 支払い要求額はプール残高で clamp する（ある分まで）。
    pub fn roll(pool_balance: i64, no_fail: bool, direct: bool, rng: &mut impl Rng) -> RollResult {
        let base_draw = rng.gen_range(BASE_MIN_COINS..=BASE_MAX_COINS);
        let fail_rate = if direct { DIRECT_FAIL_RATE } else { FAIL_RATE };
        let mut failed = rng.gen::<f64>() < fail_rate;
        if no_fail {
            failed = false;
        }
        let base_amount = if failed { 0 } else { base_draw };
        let jackpot_rate = if direct {
            DIRECT_JACKPOT_RATE
        } else {
            JACKPOT_RATE
        };
        let jackpot_draw = rng.gen::<f64>() < jackpot_rate;
        let mut extra = 0i64;
        if jackpot_draw {
            let mut rate = rng.gen_range(JACKPOT_POOL_MIN_RATE..JACKPOT_POOL_MAX_RATE);
            if direct {
                rate *= DIRECT_JACKPOT_MULTIPLIER;
            }
            extra = if pool_balance > 0 {
                ((pool_balance as f64 * rate) as i64).max(1)
            } else {
                0
            };
            extra = extra.min(JACKPOT_CAP_COINS);
        }
        let requested = base_amount + extra;
        RollResult {
            coins: requested.max(0).min(pool_balance.max(0)),
            requested,
            base: base_amount,
            failed,
            jackpot: jackpot_draw && extra > 0,
            extra,
            direct,
        }
    }

    /// セッションの1回分を消費して産出を確定する。
    /// セッションが無い場合はエラー（状態は不変）。
    pub fn dig(
        &mut self,
        user_id: &str,
        pool_balance: i64,
        now: f64,
        no_fail: bool,
        rng: &mut impl Rng,
    ) -> Result<DigResult, String> {
        let user = self.user_mut(user_id);
        if user.session_left <= 0 {
            return Err("採掘セッションが始まっていません。".to_string());
        }
        let user_before = user.clone();
        let direct = user.direct;
        // E-15: 前の掘りからの間隔が最小間隔未満なら不足分を記録する
        // （この掘り自体は原典どおり即座に成立する）。
        let mut interval_debt = 0.0f64;
        if let Some(last_dig) = user.last_dig {
            let elapsed = (now - last_dig).max(0.0);
            interval_debt = (MIN_DIG_INTERVAL_SECONDS - elapsed).max(0.0);
        }
        user.session_debt += interval_debt;
        user.last_dig = Some(now);
        user.session_left -= 1;
        if user.session_left <= 0 {
            user.direct = false;
            // 掘り切り: 解禁時刻は開始＋60秒＋間隔不足分の合計。
            let base = user.last.unwrap_or(now);
            user.ready_at = Some(base + COOLDOWN_SECONDS + user.session_debt);
        }
        let session_left = user.session_left;
        let roll = Self::roll(pool_balance, no_fail, direct, rng);
        Ok(DigResult {
            roll,
            session_left,
            user_before,
            interval_debt,
            last_dig_after: now,
        })
    }

    /// 追加の1掘り分の抽選（採掘ドリンク／編成ボーナス用）。
    /// セッションは消費しない。通常ダイス（直下掘りの特殊ダイスにしない）。
    pub fn roll_bonus(pool_balance: i64, no_fail: bool, rng: &mut impl Rng) -> RollResult {
        Self::roll(pool_balance, no_fail, false, rng)
    }

    /// dig の巻き戻し（プールの支払いやコイン反映に失敗したとき用）。
    ///
    /// E-4 対応の差分方式: スナップショットで丸ごと上書きせず、
    /// この dig が変えた分だけを戻す。同時 dig の消費は巻き戻らない。
    pub fn rollback_dig(&mut self, user_id: &str, result: &DigResult) {
        let before = &result.user_before;
        let user = self.user_mut(user_id);
        user.session_left += 1;
        if result.interval_debt != 0.0 {
            user.session_debt = (user.session_debt - result.interval_debt).max(0.0);
        }
        if user.last_dig == Some(result.last_dig_after) {
            user.last_dig = before.last_dig;
        }
        if before.session_left == 1 && user.session_left == 1 {
            user.direct = before.direct;
            user.ready_at = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(99)
    }

    #[test]
    fn roll_invariants() {
        let mut r = rng();
        for _ in 0..1000 {
            let roll = MiningState::roll(100_000, false, false, &mut r);
            assert!(roll.coins >= 0 && roll.coins <= 100_000);
            assert_eq!(roll.requested, roll.base + roll.extra);
            assert!(roll.base == 0 || (BASE_MIN_COINS..=BASE_MAX_COINS).contains(&roll.base));
            if roll.failed {
                assert_eq!(roll.base, 0);
            }
            assert!(roll.extra <= JACKPOT_CAP_COINS);
            if roll.jackpot {
                assert!(roll.extra >= 1);
            }
        }
    }

    #[test]
    fn roll_rates_are_roughly_as_specified() {
        let mut r = StdRng::seed_from_u64(2026);
        let n = 20_000;
        let mut fails = 0;
        let mut jackpots = 0;
        for _ in 0..n {
            let roll = MiningState::roll(1_000_000, false, false, &mut r);
            if roll.failed {
                fails += 1;
            }
            if roll.jackpot {
                jackpots += 1;
            }
        }
        let fail_rate = fails as f64 / n as f64;
        let jackpot_rate = jackpots as f64 / n as f64;
        assert!((fail_rate - FAIL_RATE).abs() < 0.02, "fail {fail_rate}");
        assert!(
            (jackpot_rate - JACKPOT_RATE).abs() < 0.02,
            "jackpot {jackpot_rate}"
        );
    }

    #[test]
    fn roll_no_fail_and_pool_clamp() {
        let mut r = rng();
        for _ in 0..200 {
            let roll = MiningState::roll(100, true, false, &mut r);
            assert!(!roll.failed);
            assert!(roll.base >= BASE_MIN_COINS);
            assert!(roll.coins <= 100);
        }
        // プール0では何も出ない（jackpot フラグも立たない）
        let roll = MiningState::roll(0, false, false, &mut r);
        assert_eq!(roll.coins, 0);
        assert_eq!(roll.extra, 0);
        assert!(!roll.jackpot);
    }

    #[test]
    fn jackpot_extra_is_capped() {
        let mut r = StdRng::seed_from_u64(5);
        let mut saw_jackpot = false;
        for _ in 0..2000 {
            let roll = MiningState::roll(100_000_000, false, false, &mut r);
            assert!(roll.extra <= JACKPOT_CAP_COINS);
            saw_jackpot |= roll.jackpot;
        }
        assert!(saw_jackpot);
    }

    #[test]
    fn session_flow_and_cooldown() {
        let mut state = MiningState::default();
        let mut r = rng();
        // セッションが無い dig はエラー
        assert_eq!(
            state.dig("u", 1000, 0.0, false, &mut r).unwrap_err(),
            "採掘セッションが始まっていません。"
        );
        let digs = state.start_session("u", 1000.0, false, &mut r).unwrap();
        assert!((SESSION_MIN_DIGS..=SESSION_MAX_DIGS).contains(&digs));
        // 進行中は振り直さない
        assert_eq!(state.start_session("u", 1001.0, false, &mut r), Ok(digs));
        // 全部掘る（間隔を空ける）
        let mut now = 1000.0;
        for i in 0..digs {
            now += 10.0;
            let result = state.dig("u", 100_000, now, false, &mut r).unwrap();
            assert_eq!(result.session_left, digs - i - 1);
            assert_eq!(result.interval_debt, 0.0);
        }
        let status = state.status("u", now);
        assert_eq!(status.session_left, 0);
        // 解禁は開始(1000)＋60秒＝1060（間隔を空けたので不足分なし）
        assert_eq!(status.cooldown_remaining, (1060.0 - now).max(0.0));
        assert_eq!(state.status("u", 1060.0).cooldown_remaining, 0.0);
        // 解禁時刻からは新しいセッションを開始できる
        assert!(state.start_session("u", 1060.0, false, &mut r).is_ok());
    }

    #[test]
    fn cooldown_error_message_rounds_up() {
        let mut state = MiningState::default();
        let mut r = rng();
        let digs = state.start_session("u", 0.0, false, &mut r).unwrap();
        // 1回だけ掘って残りを残したままでは開始できないので、掘り切る
        let mut now = 0.0;
        for _ in 0..digs {
            now += 10.0;
            state.dig("u", 1000, now, false, &mut r).unwrap();
        }
        // 解禁は開始0＋60秒。30.5秒時点では残り29.5秒 → 約30秒と切り上げ
        let err = state.start_session("u", 30.5, false, &mut r).unwrap_err();
        assert_eq!(err, "クールタイム中です。あと約30秒で掘れます。");
    }

    #[test]
    fn fast_digs_accumulate_interval_debt() {
        let mut state = MiningState::default();
        let mut r = rng();
        // セッション回数を固定したいので直接状態を作る
        state.users.insert(
            "u".to_string(),
            MiningUser {
                last: Some(0.0),
                session_left: 3,
                direct: false,
                last_dig: None,
                session_debt: 0.0,
                ready_at: None,
            },
        );
        // 1秒間隔で3回掘る: 2回目・3回目に 2.0 秒ずつ不足
        let d1 = state.dig("u", 1000, 0.0, false, &mut r).unwrap();
        assert_eq!(d1.interval_debt, 0.0);
        let d2 = state.dig("u", 1000, 1.0, false, &mut r).unwrap();
        assert_eq!(d2.interval_debt, 2.0);
        let d3 = state.dig("u", 1000, 2.0, false, &mut r).unwrap();
        assert_eq!(d3.interval_debt, 2.0);
        // 解禁 = 開始0 + 60 + 不足計4 = 64
        let user = &state.users["u"];
        assert_eq!(user.ready_at, Some(64.0));
        let status = state.status("u", 60.0);
        assert_eq!(status.cooldown_remaining, 4.0);
    }

    #[test]
    fn direct_session_uses_direct_dice_and_flag_drops() {
        let mut state = MiningState::default();
        let mut r = StdRng::seed_from_u64(3);
        state.users.insert(
            "u".to_string(),
            MiningUser {
                last: Some(0.0),
                session_left: 1,
                direct: true,
                last_dig: None,
                session_debt: 0.0,
                ready_at: None,
            },
        );
        let result = state.dig("u", 1000, 10.0, false, &mut r).unwrap();
        assert!(result.roll.direct);
        // 掘り切りでフラグは落ちる
        assert!(!state.users["u"].direct);
    }

    #[test]
    fn rollback_restores_only_the_dig_delta() {
        let mut state = MiningState::default();
        let mut r = rng();
        state.users.insert(
            "u".to_string(),
            MiningUser {
                last: Some(0.0),
                session_left: 2,
                direct: false,
                last_dig: None,
                session_debt: 0.0,
                ready_at: None,
            },
        );
        let d1 = state.dig("u", 1000, 0.0, false, &mut r).unwrap();
        let d2 = state.dig("u", 1000, 1.0, false, &mut r).unwrap();
        assert_eq!(state.users["u"].session_left, 0);
        // d1 だけ巻き戻す: d2 の消費（1回分と不足2.0）は残る
        state.rollback_dig("u", &d1);
        let user = &state.users["u"];
        assert_eq!(user.session_left, 1);
        assert_eq!(user.session_debt, 2.0);
        // last_dig は d2 のスタンプのまま（d1 のものには戻らない）
        assert_eq!(user.last_dig, Some(1.0));
        let _ = d2;
    }

    #[test]
    fn rollback_final_dig_restores_direct_and_ready_at() {
        let mut state = MiningState::default();
        let mut r = rng();
        state.users.insert(
            "u".to_string(),
            MiningUser {
                last: Some(0.0),
                session_left: 1,
                direct: true,
                last_dig: None,
                session_debt: 0.0,
                ready_at: None,
            },
        );
        let d = state.dig("u", 1000, 5.0, false, &mut r).unwrap();
        assert_eq!(state.users["u"].session_left, 0);
        assert!(state.users["u"].ready_at.is_some());
        state.rollback_dig("u", &d);
        let user = &state.users["u"];
        assert_eq!(user.session_left, 1);
        assert!(user.direct);
        assert_eq!(user.ready_at, None);
        assert_eq!(user.last_dig, None);
    }
}
