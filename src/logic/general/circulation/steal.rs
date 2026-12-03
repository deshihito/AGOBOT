//! 盗む（steal）: コインの新規創出を一切しないゼロサムの PvP 移転の制約。
//! 元: core/general/circulation/steal.py
//!
//! このモジュールが持つのは制約の定数・クールダウン状態・成否の抽選まで。
//! コインの実移動は呼び出し側が wallet の原子的な経路で行う。
//! JSON 保存・バッチフラッシュは対象外。
//!
//! Python 版との差分:
//! - 時刻は datetime の代わりに Unix 秒（f64）で受ける。「今日」は
//!   JST の日付で判定する（cog は JST の now を渡すため等価）。
//! - 状態の `last` は ISO 文字列ではなく Unix 秒で保持する。
//!   clean 時、オフセット付き ISO 文字列は Unix 秒へ変換し、
//!   オフセット無し・形式不正は「記録なし」に倒す（モジュール冒頭参照）。
//! - check の不可理由は ItemError の文言そのものを Err で返す。

use super::{jst_date_string, parse_iso_datetime_epoch, Json};
use rand::Rng;
use std::collections::BTreeMap;

/// 盗みの成功率。
pub const SUCCESS_RATE: f64 = 0.40;

/// 盗める額の割合（対象残高に対する比率）。
pub const STEAL_BALANCE_RATE: f64 = 0.05;

/// 盗める額の絶対上限。
pub const STEAL_MAX_AMOUNT: i64 = 500;

/// 対象の最低残高の閾値。これ未満の相手からは盗めない（保護）。
pub const TARGET_MIN_BALANCE: i64 = 1000;

/// 失敗時に実行者が対象へ払う罰金。実行者の残高がこれ未満なら
/// 残高全額が上限になる。
pub const FINE_AMOUNT: i64 = 100;

/// 実行者のクールダウン（秒）。
pub const ACTOR_COOLDOWN_SECONDS: f64 = 3600.0;

/// 対象側のクールダウン（秒）。この間、その対象は誰からも盗まれない。
pub const TARGET_COOLDOWN_SECONDS: f64 = 6.0 * 3600.0;

/// 実行者の1日あたりの実行回数上限。
pub const DAILY_ACTOR_LIMIT: i64 = 3;

/// 保存フラッシュの間引き（保存自体は対象外だが定数は原本どおり残す）。
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

/// 対象残高から盗める額。閾値未満の対象は保護され0を返す。
/// rate_multiplier / cap_multiplier はアイテム効果で割合と上限を
/// 引き上げるための補正で、既定は無補正（1.0）。
pub fn steal_amount(target_balance: i64, rate_multiplier: f64, cap_multiplier: f64) -> i64 {
    if target_balance < TARGET_MIN_BALANCE {
        return 0;
    }
    let amount = (target_balance as f64 * STEAL_BALANCE_RATE * rate_multiplier.max(0.0)) as i64;
    let cap = (STEAL_MAX_AMOUNT as f64 * cap_multiplier.max(0.0)) as i64;
    amount.min(cap).max(1)
}

/// 失敗時の罰金額（実行者の残高が上限。残高0なら罰金も0）。
pub fn fine_amount(actor_balance: i64) -> i64 {
    FINE_AMOUNT.min(actor_balance.max(0))
}

/// 実行者の状態（Python 版 actors のエントリと 1:1）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActorEntry {
    /// 最終実行時刻（Unix 秒）。記録なし・解釈不能は None。
    pub last: Option<f64>,
    /// 最終実行日（JST の "YYYY-MM-DD"）。
    pub day: Option<String>,
    pub count: i64,
}

/// 対象の状態（Python 版 targets のエントリと 1:1）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TargetEntry {
    /// 最後に狙われた時刻（Unix 秒）。
    pub last: Option<f64>,
}

/// 盗みのクールダウン・1日回数の状態全体。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StealState {
    pub actors: BTreeMap<String, ActorEntry>,
    pub targets: BTreeMap<String, TargetEntry>,
}

fn clean_last(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Str(text)) => parse_iso_datetime_epoch(text),
        _ => None,
    }
}

impl StealState {
    /// Python 版 `_clean_state`。actors は壊れたエントリを読み飛ばし、
    /// count は int（bool は int として数える Python の isinstance の
    /// 癖も再現: True は 1）で正の値だけ、targets は last が文字列の
    /// エントリだけを取り込む。
    pub fn clean(raw: &Json) -> Self {
        let mut state = StealState::default();
        let Some(_) = raw.as_obj() else {
            return state;
        };
        if let Some(Json::Obj(actors)) = raw.get("actors") {
            for (uid, entry) in actors {
                let Some(_) = entry.as_obj() else {
                    continue;
                };
                let count = match entry.get("count") {
                    Some(Json::Int(n)) if *n > 0 => *n,
                    Some(Json::Bool(true)) => 1,
                    _ => 0,
                };
                state.actors.insert(
                    uid.clone(),
                    ActorEntry {
                        last: clean_last(entry.get("last")),
                        day: match entry.get("day") {
                            Some(Json::Str(text)) => Some(text.clone()),
                            _ => None,
                        },
                        count,
                    },
                );
            }
        }
        if let Some(Json::Obj(targets)) = raw.get("targets") {
            for (uid, entry) in targets {
                let Some(_) = entry.as_obj() else {
                    continue;
                };
                // Python 版は last が文字列のエントリだけを取り込む
                if !matches!(entry.get("last"), Some(Json::Str(_))) {
                    continue;
                }
                state.targets.insert(
                    uid.clone(),
                    TargetEntry {
                        last: clean_last(entry.get("last")),
                    },
                );
            }
        }
        state
    }
}

/// 表示用: 実行者クールダウン残りと今日の実行回数。
#[derive(Debug, Clone, PartialEq)]
pub struct ActorStatus {
    pub cooldown_remaining: f64,
    pub today_count: i64,
    pub daily_limit: i64,
}

/// reserve の予約票。commit / rollback のどちらかで確定する。
#[derive(Debug, Clone, PartialEq)]
pub struct Reservation {
    pub actor_id: String,
    pub target_id: String,
    actor_before: Option<ActorEntry>,
    target_before: Option<TargetEntry>,
    pub active: bool,
}

/// 盗みのクールダウン・1日回数の状態と成否の抽選（保存は対象外）。
#[derive(Debug, Clone, Default)]
pub struct StealStore {
    state: StealState,
}

fn remaining(last: Option<f64>, cooldown: f64, now: f64) -> f64 {
    match last {
        Some(last) => (cooldown - (now - last)).max(0.0),
        None => 0.0,
    }
}

impl StealStore {
    pub fn new(state: StealState) -> Self {
        StealStore { state }
    }

    pub fn from_json(raw: &Json) -> Self {
        StealStore::new(StealState::clean(raw))
    }

    pub fn state(&self) -> &StealState {
        &self.state
    }

    fn actor_entry(&mut self, user_id: &str) -> &mut ActorEntry {
        self.state.actors.entry(user_id.to_string()).or_default()
    }

    /// 表示用: 実行者クールダウン残りと今日の実行回数。
    pub fn actor_status(&mut self, user_id: &str, now: f64) -> ActorStatus {
        let today = jst_date_string(now);
        let actor = self.actor_entry(user_id);
        ActorStatus {
            cooldown_remaining: remaining(actor.last, ACTOR_COOLDOWN_SECONDS, now),
            today_count: if actor.day.as_deref() == Some(today.as_str()) {
                actor.count
            } else {
                0
            },
            daily_limit: DAILY_ACTOR_LIMIT,
        }
    }

    pub fn target_cooldown_remaining(&self, target_id: &str, now: f64) -> f64 {
        let entry = self.state.targets.get(target_id);
        remaining(entry.and_then(|e| e.last), TARGET_COOLDOWN_SECONDS, now)
    }

    /// 実行可否の判定。不可なら ItemError の文言を Err で返す。
    /// 状態は変えない（actor エントリの空エントリ作成を除く）。
    /// 戻り値は今日の実行回数。
    fn check_locked(&mut self, actor_id: &str, target_id: &str, now: f64) -> Result<i64, String> {
        let today = jst_date_string(now);
        let actor = self.actor_entry(actor_id);
        let actor_remaining = remaining(actor.last, ACTOR_COOLDOWN_SECONDS, now);
        if actor_remaining > 0.0 {
            let minutes = (actor_remaining / 60.0).floor() as i64
                + if actor_remaining % 60.0 != 0.0 { 1 } else { 0 };
            return Err(format!(
                "盗みは1時間に1回までです。あと約{minutes}分で実行できます。"
            ));
        }
        let count = if actor.day.as_deref() == Some(today.as_str()) {
            actor.count
        } else {
            0
        };
        if count >= DAILY_ACTOR_LIMIT {
            return Err(format!(
                "今日の盗みは上限（{DAILY_ACTOR_LIMIT}回）に達しています。"
            ));
        }
        let target_remaining = self.target_cooldown_remaining(target_id, now);
        if target_remaining > 0.0 {
            let hours = target_remaining / 3600.0;
            return Err(format!(
                "その相手はしばらく狙えません（保護期間中、あと約{hours:.1}時間）。"
            ));
        }
        Ok(count)
    }

    /// 実行可否の事前判定。不可なら Err（状態は不変）。
    /// ギルド限定・対象保護（残高の閾値）はコイン残高が要るため
    /// 呼び出し側が判定し、ここではクールダウンと回数だけを見る。
    pub fn check(&mut self, actor_id: &str, target_id: &str, now: f64) -> Result<(), String> {
        self.check_locked(actor_id, target_id, now).map(|_| ())
    }

    /// 判定と仮記録を1操作で行う予約。
    /// check が通れば、その場で実行者クールダウン・1日回数・対象保護を
    /// 仮記録する。処理が成立したら commit_reservation、成立しなかったら
    /// rollback_reservation を呼ぶこと。不可なら Err（状態は不変）。
    pub fn reserve(
        &mut self,
        actor_id: &str,
        target_id: &str,
        now: f64,
    ) -> Result<Reservation, String> {
        let today = jst_date_string(now);
        let actor_before = self.state.actors.get(actor_id).cloned();
        let target_before = self.state.targets.get(target_id).cloned();
        let count = self.check_locked(actor_id, target_id, now)?;
        let actor = self.actor_entry(actor_id);
        actor.last = Some(now);
        actor.day = Some(today);
        actor.count = count + 1;
        self.state
            .targets
            .insert(target_id.to_string(), TargetEntry { last: Some(now) });
        Ok(Reservation {
            actor_id: actor_id.to_string(),
            target_id: target_id.to_string(),
            actor_before,
            target_before,
            active: true,
        })
    }

    /// 予約を確定する（仮記録がそのまま本記録になる）。冪等。
    pub fn commit_reservation(&self, reservation: &mut Reservation) {
        reservation.active = false;
    }

    /// 予約を取り消し、予約前の actor／target 状態だけを復元する。冪等。
    pub fn rollback_reservation(&mut self, reservation: &mut Reservation) {
        if !reservation.active {
            return;
        }
        reservation.active = false;
        match &reservation.actor_before {
            None => {
                self.state.actors.remove(&reservation.actor_id);
            }
            Some(before) => {
                self.state
                    .actors
                    .insert(reservation.actor_id.clone(), before.clone());
            }
        }
        match &reservation.target_before {
            None => {
                self.state.targets.remove(&reservation.target_id);
            }
            Some(before) => {
                self.state
                    .targets
                    .insert(reservation.target_id.clone(), before.clone());
            }
        }
    }

    /// 成否の抽選（成功率 SUCCESS_RATE + アイテム補正、上限 0.95）。
    pub fn roll_success<R: Rng + ?Sized>(&self, rng: &mut R, rate_bonus: f64) -> bool {
        let rate = (SUCCESS_RATE + rate_bonus.max(0.0)).min(0.95);
        rng.gen::<f64>() < rate
    }

    /// 実行が成立した（コイン移動まで完了した）時点で呼ぶ記録。
    pub fn record_attempt(&mut self, actor_id: &str, target_id: &str, now: f64) {
        let today = jst_date_string(now);
        let actor = self.actor_entry(actor_id);
        let count = if actor.day.as_deref() == Some(today.as_str()) {
            actor.count
        } else {
            0
        };
        actor.last = Some(now);
        actor.day = Some(today);
        actor.count = count + 1;
        self.state
            .targets
            .insert(target_id.to_string(), TargetEntry { last: Some(now) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::general::circulation::parse_json_str;
    use rand::SeedableRng;

    /// 2026-03-02T10:00:00+09:00 の Unix 秒。
    const NOW: f64 = 1_772_413_200.0;

    fn empty_store() -> StealStore {
        StealStore::default()
    }

    #[test]
    fn constants_match() {
        assert_eq!(SUCCESS_RATE, 0.40);
        assert_eq!(STEAL_BALANCE_RATE, 0.05);
        assert_eq!(STEAL_MAX_AMOUNT, 500);
        assert_eq!(TARGET_MIN_BALANCE, 1000);
        assert_eq!(FINE_AMOUNT, 100);
        assert_eq!(ACTOR_COOLDOWN_SECONDS, 3600.0);
        assert_eq!(TARGET_COOLDOWN_SECONDS, 21600.0);
        assert_eq!(DAILY_ACTOR_LIMIT, 3);
    }

    #[test]
    fn steal_amount_oracle() {
        // Python 原本の実測
        let cases: [(i64, i64); 8] = [
            (0, 0),
            (999, 0),
            (1000, 50),
            (1001, 50),
            (5000, 250),
            (10000, 500),
            (10001, 500),
            (123456, 500),
        ];
        for (balance, expected) in cases {
            assert_eq!(
                steal_amount(balance, 1.0, 1.0),
                expected,
                "balance={balance}"
            );
        }
        // 補正: 率2倍でも上限500、率0でも最低1、負の補正は0に倒れる
        assert_eq!(steal_amount(10000, 2.0, 1.0), 500);
        assert_eq!(steal_amount(10000, 1.0, 3.0), 500);
        assert_eq!(steal_amount(10000, 0.0, 1.0), 1);
        assert_eq!(steal_amount(1000, 0.001, 1.0), 1);
        assert_eq!(steal_amount(10000, -1.0, 1.0), 1);
    }

    #[test]
    fn fine_amount_oracle() {
        let cases: [(i64, i64); 6] = [
            (-50, 0),
            (0, 0),
            (50, 50),
            (100, 100),
            (101, 100),
            (10000, 100),
        ];
        for (balance, expected) in cases {
            assert_eq!(fine_amount(balance), expected, "balance={balance}");
        }
    }

    #[test]
    fn clean_state_oracle() {
        // Python 原本の実測: "3" は dict でないので落ち、"4" の count=True は
        // int として 1 になる。targets は last が文字列のものだけ残る
        let state = StealState::clean(
            &parse_json_str(
                r#"{"actors": {"1": {"last": "2026-03-02T10:00:00+09:00", "day": "2026-01-01", "count": 2}, "2": {"last": 5, "count": -1}, "3": "junk", "4": {"count": true}}, "targets": {"9": {"last": "2026-03-02T10:00:00+09:00"}, "8": {"last": 3}, "7": "junk"}}"#,
            )
            .expect("json"),
        );
        assert_eq!(state.actors.len(), 3);
        let one = &state.actors["1"];
        assert_eq!(one.last, Some(NOW));
        assert_eq!(one.day.as_deref(), Some("2026-01-01"));
        assert_eq!(one.count, 2);
        let two = &state.actors["2"];
        assert_eq!(two.last, None);
        assert_eq!(two.count, 0);
        assert_eq!(state.actors["4"].count, 1);
        assert_eq!(state.targets.len(), 1);
        assert_eq!(state.targets["9"].last, Some(NOW));
        // dict でなければ空
        assert_eq!(
            StealState::clean(&parse_json_str("[1]").expect("json")),
            StealState::default()
        );
    }

    #[test]
    fn reserve_commit_rollback_oracle() {
        let mut store = empty_store();
        assert_eq!(
            store.actor_status("100", NOW),
            ActorStatus {
                cooldown_remaining: 0.0,
                today_count: 0,
                daily_limit: 3
            }
        );
        assert!(store.check("100", "200", NOW).is_ok());
        let mut reservation = store.reserve("100", "200", NOW).expect("reserve");
        assert!(reservation.active);
        // 仮記録が即座に効く
        assert_eq!(store.actor_status("100", NOW).cooldown_remaining, 3600.0);
        assert_eq!(store.actor_status("100", NOW).today_count, 1);
        assert_eq!(store.target_cooldown_remaining("200", NOW), 21600.0);
        assert_eq!(
            store.check("100", "300", NOW).unwrap_err(),
            "盗みは1時間に1回までです。あと約60分で実行できます。"
        );
        assert_eq!(
            store.check("101", "200", NOW).unwrap_err(),
            "その相手はしばらく狙えません（保護期間中、あと約6.0時間）。"
        );
        // ロールバックで完全に戻る（冪等）
        store.rollback_reservation(&mut reservation);
        assert_eq!(store.actor_status("100", NOW).cooldown_remaining, 0.0);
        assert_eq!(store.actor_status("100", NOW).today_count, 0);
        assert_eq!(store.target_cooldown_remaining("200", NOW), 0.0);
        store.rollback_reservation(&mut reservation);
        // commit 後の rollback は無効
        let mut reservation = store.reserve("100", "200", NOW).expect("reserve");
        store.commit_reservation(&mut reservation);
        store.rollback_reservation(&mut reservation);
        assert_eq!(store.actor_status("100", NOW).today_count, 1);
        assert_eq!(store.target_cooldown_remaining("200", NOW), 21600.0);
    }

    #[test]
    fn cooldown_remaining_values() {
        let mut store = empty_store();
        store.record_attempt("100", "200", NOW);
        assert_eq!(
            store.actor_status("100", NOW + 1800.0).cooldown_remaining,
            1800.0
        );
        assert_eq!(
            store.actor_status("100", NOW + 3601.0).cooldown_remaining,
            0.0
        );
        assert_eq!(
            store.target_cooldown_remaining("200", NOW + 3600.0),
            18000.0
        );
        // 日付が変われば回数はリセットされる（JST の翌日）
        let next_day = NOW + 86400.0;
        assert_eq!(store.actor_status("100", next_day).today_count, 0);
    }

    #[test]
    fn check_error_messages() {
        // 1日上限
        let mut store = StealStore::from_json(
            &parse_json_str(
                r#"{"actors": {"100": {"last": null, "day": "2026-03-02", "count": 3}}, "targets": {}}"#,
            )
            .expect("json"),
        );
        assert_eq!(
            store.check("100", "200", NOW).unwrap_err(),
            "今日の盗みは上限（3回）に達しています。"
        );
        // クールダウン残り10秒 → 「あと約1分」
        let mut store = StealStore::from_json(
            &parse_json_str(
                r#"{"actors": {"100": {"last": "2026-03-02T09:00:10+09:00", "day": "2026-03-02", "count": 0}}, "targets": {}}"#,
            )
            .expect("json"),
        );
        assert_eq!(store.actor_status("100", NOW).cooldown_remaining, 10.0);
        assert_eq!(
            store.check("100", "200", NOW).unwrap_err(),
            "盗みは1時間に1回までです。あと約1分で実行できます。"
        );
        // 壊れた last は残り時間 0 として扱う
        let mut store = StealStore::from_json(
            &parse_json_str(
                r#"{"actors": {"100": {"last": "garbage", "day": "2026-03-02", "count": 1}}, "targets": {}}"#,
            )
            .expect("json"),
        );
        assert_eq!(store.actor_status("100", NOW).cooldown_remaining, 0.0);
        assert_eq!(store.actor_status("100", NOW).today_count, 1);
    }

    #[test]
    fn record_attempt_counts() {
        let mut store = empty_store();
        store.reserve("100", "200", NOW).expect("reserve");
        store.record_attempt("100", "201", NOW);
        let status = store.actor_status("100", NOW + 7200.0);
        assert_eq!(status.today_count, 2);
        assert_eq!(status.cooldown_remaining, 0.0);
    }

    #[test]
    fn roll_success_rates() {
        // 乱数列自体は Python と一致しないため、境界で検証する
        let store = empty_store();
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        // 補正なし（0.40）: 大量試行で成功率が 0.40 付近に収まる
        let trials = 20_000;
        let hits = (0..trials)
            .filter(|_| store.roll_success(&mut rng, 0.0))
            .count();
        let rate = hits as f64 / trials as f64;
        assert!((rate - 0.40).abs() < 0.02, "rate={rate}");
        // 負の補正は 0 に倒れる（同じ率）
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        let hits = (0..trials)
            .filter(|_| store.roll_success(&mut rng, -1.0))
            .count();
        let rate = hits as f64 / trials as f64;
        assert!((rate - 0.40).abs() < 0.02, "rate={rate}");
        // 大きな補正は上限 0.95 でキャップされる
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let hits = (0..trials)
            .filter(|_| store.roll_success(&mut rng, 10.0))
            .count();
        let rate = hits as f64 / trials as f64;
        assert!((rate - 0.95).abs() < 0.02, "rate={rate}");
    }
}
