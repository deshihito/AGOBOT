//! 逮捕（prison）の状態と脱獄。
//! 元: core/game/hub/prison.py
//!
//! 仕様は Python 版どおり:
//! - 逮捕時間は 30 分〜1 時間の帯（発生条件は steal 判定側）
//! - 再逮捕は解除時刻が遅い方を採用（短くならない）
//! - 脱獄は逮捕中のみ・10 分に 1 回まで・成功率 30%。失敗すると
//!   残り時間が 10 分延びるが、逮捕開始から通算 60 分を超えない
//! - 期限切れは読み取り時に lazy に解除する
//!
//! 状態は Python 版どおり ISO 文字列（JST）のエントリで保持する。
//! JSON 保存・バッチフラッシュは対象外。脱獄の抽選は呼び出し側が
//! 渡す RNG で行う（Python 版は random.Random）。

use std::collections::HashMap;

use rand::Rng;

use super::{iso_jst_from_epoch, parse_iso8601, py_str_or_empty, Json};

/// 警棒の反撃による逮捕（分）。
pub const BATON_PRISON_MINUTES: f64 = 30.0;

/// 大警棒の反撃による逮捕（分）。
pub const DAI_BATON_PRISON_MINUTES: f64 = 60.0;

/// 泥帽を使って失敗したときの逮捕（分）。
pub const MUD_HAT_PRISON_MINUTES: f64 = 30.0;

/// 大泥帽を使って失敗したときの逮捕（分）。
pub const DAI_MUD_HAT_PRISON_MINUTES: f64 = 60.0;

/// 逮捕の通算上限（分）。脱獄失敗の延長はこの上限を超えない。
pub const MAX_PRISON_MINUTES: f64 = 60.0;

/// 脱獄を試みられる間隔（分）。
pub const JAILBREAK_INTERVAL_MINUTES: f64 = 10.0;

/// 脱獄の成功率。
pub const JAILBREAK_SUCCESS_RATE: f64 = 0.30;

/// 脱獄に失敗したときに延びる残り時間（分）。通算上限つき。
pub const JAILBREAK_FAIL_EXTRA_MINUTES: f64 = 10.0;

/// 1 人分の逮捕エントリ（保存形式そのまま）。
#[derive(Debug, Clone, PartialEq)]
pub struct PrisonEntry {
    /// 解除時刻（ISO 文字列）。
    pub until: String,
    pub reason: String,
    /// 逮捕開始時刻（ISO 文字列。旧データには無い）。
    pub since: Option<String>,
    /// 通算上限の時刻（ISO 文字列）。
    pub cap: Option<String>,
    /// 次に脱獄を試せる時刻（ISO 文字列）。
    pub jb_next: Option<String>,
    /// 脱獄の試行回数。
    pub jb_attempts: Option<i64>,
}

impl PrisonEntry {
    fn fresh() -> Self {
        PrisonEntry {
            until: String::new(),
            reason: String::new(),
            since: None,
            cap: None,
            jb_next: None,
            jb_attempts: None,
        }
    }
}

/// Python の `_clean_state`: until が文字列の dict エントリだけ残す。
/// jb_attempts は isinstance(int) かつ正のときだけ残す
/// （bool は int 扱いで True → 1 になる Python の癖も再現）。
pub fn clean_state(raw: &Json) -> HashMap<String, PrisonEntry> {
    let mut users = HashMap::new();
    let Some(raw_users) = raw.get("users").and_then(|u| u.as_obj()) else {
        return users;
    };
    for (uid, entry) in raw_users {
        if entry.as_obj().is_none() {
            continue;
        }
        let Some(until) = entry.get("until") else {
            continue;
        };
        let Json::Str(until) = until else {
            continue;
        };
        let str_field = |key: &str| -> Option<String> {
            match entry.get(key) {
                Some(Json::Str(s)) => Some(s.clone()),
                _ => None,
            }
        };
        let jb_attempts = match entry.get("jb_attempts") {
            Some(Json::Int(n)) if *n > 0 => Some(*n),
            Some(Json::Bool(true)) => Some(1),
            _ => None,
        };
        users.insert(
            uid.clone(),
            PrisonEntry {
                until: until.clone(),
                reason: py_str_or_empty(entry.get("reason")),
                since: str_field("since"),
                cap: str_field("cap"),
                jb_next: str_field("jb_next"),
                jb_attempts,
            },
        );
    }
    users
}

/// `status` の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrisonStatus {
    pub imprisoned: bool,
    pub remaining: f64,
    /// 解除時刻（Unix 秒）。
    pub until: Option<f64>,
}

/// `jailbreak_status` の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JailbreakStatus {
    pub attempts: i64,
    /// 次に試せる時刻（Unix 秒）。
    pub next_at: Option<f64>,
    pub wait_seconds: f64,
    pub can_attempt: bool,
}

/// `attempt_jailbreak` の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JailbreakOutcome {
    /// 逮捕されていない。
    NotImprisoned,
    /// 前回の試行から間隔が空いていない（状態は不変）。
    Cooldown { wait_seconds: f64, attempts: i64 },
    /// 即時釈放した。
    Success { attempts: i64 },
    /// 残り時間が延びた（通算上限まで）。
    Failure {
        attempts: i64,
        remaining: f64,
        /// 延びた解除時刻（Unix 秒）。
        until: f64,
    },
}

/// 逮捕状態のメモリストア（Python の PrisonStore の状態遷移部）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PrisonStore {
    pub users: HashMap<String, PrisonEntry>,
}

impl PrisonStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保存 JSON の読み込み（Python の `_load`）。
    pub fn from_json(raw: &Json) -> Self {
        PrisonStore {
            users: clean_state(raw),
        }
    }

    /// 有効な解除時刻（Unix 秒）を返す。期限切れ・解釈不能は
    /// lazy に消して None。
    fn valid_until(&mut self, key: &str, now: f64) -> Option<f64> {
        let entry = self.users.get(key)?;
        let until = parse_iso8601(&entry.until);
        match until {
            Some(u) if u > now => Some(u),
            _ => {
                self.users.remove(key);
                None
            }
        }
    }

    /// ユーザーを逮捕し、解除時刻（Unix 秒）を返す。
    /// 既に逮捕中の場合は短くならないよう、遅い方の解除時刻を採用する。
    pub fn imprison(
        &mut self,
        user_id: i64,
        minutes: f64,
        hours: f64,
        reason: &str,
        now: f64,
    ) -> f64 {
        let new_until = now + minutes * 60.0 + hours * 3600.0;
        let key = user_id.to_string();
        let current = self.valid_until(&key, now);
        let until = current.map_or(new_until, |c| c.max(new_until));
        let mut entry = self
            .users
            .get(&key)
            .cloned()
            .unwrap_or_else(PrisonEntry::fresh);
        if current.is_none() {
            // 新規の逮捕: 開始時刻と通算上限（脱獄延長の天井）を記録する。
            entry.since = Some(iso_jst_from_epoch(now));
            entry.cap = Some(iso_jst_from_epoch(now + MAX_PRISON_MINUTES * 60.0));
            entry.jb_attempts = None;
            entry.jb_next = None;
        }
        entry.until = iso_jst_from_epoch(until);
        entry.reason = reason.to_string();
        self.users.insert(key, entry);
        until
    }

    pub fn is_imprisoned(&mut self, user_id: i64, now: f64) -> bool {
        self.valid_until(&user_id.to_string(), now).is_some()
    }

    pub fn remaining_seconds(&mut self, user_id: i64, now: f64) -> f64 {
        match self.valid_until(&user_id.to_string(), now) {
            None => 0.0,
            Some(until) => (until - now).max(0.0),
        }
    }

    /// 表示用: 逮捕中かどうかと残り秒数・解除時刻。
    pub fn status(&mut self, user_id: i64, now: f64) -> PrisonStatus {
        match self.valid_until(&user_id.to_string(), now) {
            None => PrisonStatus {
                imprisoned: false,
                remaining: 0.0,
                until: None,
            },
            Some(until) => PrisonStatus {
                imprisoned: true,
                remaining: (until - now).max(0.0),
                until: Some(until),
            },
        }
    }

    /// 逮捕を即時解除する（脱獄成功時）。解除したら true。
    pub fn release(&mut self, user_id: i64) -> bool {
        self.users.remove(&user_id.to_string()).is_some()
    }

    /// 表示用: 脱獄の試行回数・次に試せるまでの秒数。
    /// Python 版どおり、逮捕の有効期限は見ずにエントリを直接読む。
    pub fn jailbreak_status(&self, user_id: i64, now: f64) -> JailbreakStatus {
        let entry = self.users.get(&user_id.to_string());
        let attempts = entry.and_then(|e| e.jb_attempts).unwrap_or(0);
        let next_at = entry
            .and_then(|e| e.jb_next.as_deref())
            .and_then(parse_iso8601);
        let wait = next_at.map_or(0.0, |n| (n - now).max(0.0));
        JailbreakStatus {
            attempts,
            next_at,
            wait_seconds: wait,
            can_attempt: wait <= 0.0,
        }
    }

    /// 脱獄を 1 回試みる。抽選は `rng` の [0, 1) 一様乱数で行う。
    pub fn attempt_jailbreak(
        &mut self,
        user_id: i64,
        now: f64,
        rng: &mut impl Rng,
    ) -> JailbreakOutcome {
        let key = user_id.to_string();
        let Some(until) = self.valid_until(&key, now) else {
            return JailbreakOutcome::NotImprisoned;
        };
        let jb = self.jailbreak_status(user_id, now);
        if !jb.can_attempt {
            return JailbreakOutcome::Cooldown {
                wait_seconds: jb.wait_seconds,
                attempts: jb.attempts,
            };
        }
        let attempts = jb.attempts + 1;
        {
            let entry = self.users.get_mut(&key).expect("entry exists");
            entry.jb_attempts = Some(attempts);
            entry.jb_next = Some(iso_jst_from_epoch(now + JAILBREAK_INTERVAL_MINUTES * 60.0));
        }
        if rng.gen::<f64>() < JAILBREAK_SUCCESS_RATE {
            self.users.remove(&key);
            return JailbreakOutcome::Success { attempts };
        }
        let entry = self.users.get_mut(&key).expect("entry exists");
        let cap = entry.cap.as_deref().and_then(parse_iso8601);
        let mut new_until = until + JAILBREAK_FAIL_EXTRA_MINUTES * 60.0;
        if let Some(cap) = cap {
            new_until = new_until.min(cap);
        }
        new_until = new_until.max(until);
        entry.until = iso_jst_from_epoch(new_until);
        JailbreakOutcome::Failure {
            attempts,
            remaining: (new_until - now).max(0.0),
            until: new_until,
        }
    }
}

/// 残り時間の表示（分未満は「1分未満」、時間超は小数 1 桁の時間）。
pub fn format_remaining(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    if seconds < 60.0 {
        return "1分未満".to_string();
    }
    let minutes = (seconds / 60.0).floor() as i64 + if seconds % 60.0 != 0.0 { 1 } else { 0 };
    if minutes >= 60 {
        format!("約{:.1}時間", minutes as f64 / 60.0)
    } else {
        format!("約{}分", minutes)
    }
}

/// 逮捕中ならマネー系操作の拒否文を返し、自由なら None を返す。
pub fn block_message(store: &mut PrisonStore, user_id: i64, now: f64) -> Option<String> {
    let remaining = store.remaining_seconds(user_id, now);
    if remaining <= 0.0 {
        return None;
    }
    Some(format!(
        "🚔 逮捕中です（釈放まであと{}）。マネー系の操作はできません。",
        format_remaining(remaining)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// 2026-11-06 12:00 JST の Unix 秒。
    const NOW: f64 = 1793934000.0;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn format_remaining_matches_python() {
        // Python 実測
        let cases = [
            (0.0, "1分未満"),
            (30.0, "1分未満"),
            (59.9, "1分未満"),
            (60.0, "約1分"),
            (61.0, "約2分"),
            (90.0, "約2分"),
            (119.0, "約2分"),
            (120.0, "約2分"),
            (121.0, "約3分"),
            (1800.0, "約30分"),
            (3540.0, "約59分"),
            (3599.0, "約1.0時間"),
            (3600.0, "約1.0時間"),
            (5400.0, "約1.5時間"),
            (7200.0, "約2.0時間"),
            (86400.0, "約24.0時間"),
        ];
        for (sec, expected) in cases {
            assert_eq!(format_remaining(sec), expected, "seconds={}", sec);
        }
    }

    #[test]
    fn imprison_and_extend_matches_python() {
        let mut store = PrisonStore::new();
        let until = store.imprison(100, BATON_PRISON_MINUTES, 0.0, "警棒", NOW);
        assert_eq!(until, NOW + 1800.0);
        let entry = &store.users["100"];
        assert_eq!(entry.until, "2026-11-06T12:30:00+09:00");
        assert_eq!(entry.since.as_deref(), Some("2026-11-06T12:00:00+09:00"));
        assert_eq!(entry.cap.as_deref(), Some("2026-11-06T13:00:00+09:00"));
        assert_eq!(entry.reason, "警棒");
        assert!(store.is_imprisoned(100, NOW));
        assert_eq!(store.remaining_seconds(100, NOW), 1800.0);
        let status = store.status(100, NOW);
        assert!(status.imprisoned);
        assert_eq!(status.until, Some(NOW + 1800.0));
        // 短い再逮捕では縮まない
        let until = store.imprison(100, 10.0, 0.0, "x", NOW);
        assert_eq!(until, NOW + 1800.0);
        // 長い再逮捕では延びる（開始・上限は最初の逮捕のまま）
        let until = store.imprison(100, 45.0, 0.0, "y", NOW);
        assert_eq!(until, NOW + 2700.0);
        let entry = &store.users["100"];
        assert_eq!(entry.since.as_deref(), Some("2026-11-06T12:00:00+09:00"));
        assert_eq!(entry.reason, "y");
        // 期限切れは lazy に消える
        assert!(!store.is_imprisoned(100, NOW + 3000.0));
        assert!(store.users.is_empty());
        assert_eq!(store.remaining_seconds(100, NOW), 0.0);
    }

    #[test]
    fn jailbreak_success_releases() {
        let mut store = PrisonStore::new();
        store.imprison(200, 60.0, 0.0, "大警棒", NOW);
        let jb = store.jailbreak_status(200, NOW);
        assert_eq!(jb.attempts, 0);
        assert_eq!(jb.next_at, None);
        assert!(jb.can_attempt);
        // StdRng seed 2 の初回 f64 は 0.2973 < 0.30 → 成功
        let mut rng = StdRng::seed_from_u64(2);
        let outcome = store.attempt_jailbreak(200, NOW, &mut rng);
        assert_eq!(outcome, JailbreakOutcome::Success { attempts: 1 });
        assert!(store.users.is_empty());
    }

    #[test]
    fn jailbreak_failure_extends_and_cools_down() {
        let mut store = PrisonStore::new();
        store.imprison(300, 30.0, 0.0, "泥帽", NOW);
        // StdRng seed 1 の初回 f64 は 0.9742 >= 0.30 → 失敗
        let mut rng = StdRng::seed_from_u64(1);
        let outcome = store.attempt_jailbreak(300, NOW, &mut rng);
        assert_eq!(
            outcome,
            JailbreakOutcome::Failure {
                attempts: 1,
                remaining: 2400.0,
                until: NOW + 2400.0,
            }
        );
        let entry = &store.users["300"];
        assert_eq!(entry.until, "2026-11-06T12:40:00+09:00");
        assert_eq!(entry.jb_attempts, Some(1));
        assert_eq!(entry.jb_next.as_deref(), Some("2026-11-06T12:10:00+09:00"));
        // 5 分後はクールダウン中（あと 300 秒）
        let mut rng = StdRng::seed_from_u64(2);
        let outcome = store.attempt_jailbreak(300, NOW + 300.0, &mut rng);
        assert_eq!(
            outcome,
            JailbreakOutcome::Cooldown {
                wait_seconds: 300.0,
                attempts: 1,
            }
        );
        // 逮捕されていないユーザーは not_imprisoned
        let outcome = store.attempt_jailbreak(999, NOW, &mut rng);
        assert_eq!(outcome, JailbreakOutcome::NotImprisoned);
        // ブロック文
        assert_eq!(
            block_message(&mut store, 300, NOW).as_deref(),
            Some("🚔 逮捕中です（釈放まであと約40分）。マネー系の操作はできません。")
        );
        assert_eq!(block_message(&mut store, 999, NOW), None);
    }

    #[test]
    fn jailbreak_failure_respects_cap() {
        let mut store = PrisonStore::new();
        // 60 分の逮捕は cap == until なので、失敗しても延びない
        store.imprison(400, 60.0, 0.0, "", NOW);
        let mut rng = StdRng::seed_from_u64(1);
        let outcome = store.attempt_jailbreak(400, NOW, &mut rng);
        assert_eq!(
            outcome,
            JailbreakOutcome::Failure {
                attempts: 1,
                remaining: 3600.0,
                until: NOW + 3600.0,
            }
        );
    }

    #[test]
    fn release_removes_entry() {
        let mut store = PrisonStore::new();
        store.imprison(100, 30.0, 0.0, "", NOW);
        assert!(store.release(100));
        assert!(!store.release(100));
        assert!(!store.is_imprisoned(100, NOW));
    }

    #[test]
    fn clean_state_matches_python() {
        let raw = obj(vec![(
            "users",
            obj(vec![
                (
                    "1",
                    obj(vec![
                        ("until", Json::Str("2026-11-06T13:00:00+09:00".into())),
                        ("reason", Json::Str("r".into())),
                        ("since", Json::Str("2026-11-06T12:00:00+09:00".into())),
                        ("cap", Json::Str("2026-11-06T13:00:00+09:00".into())),
                        ("jb_next", Json::Str("2026-11-06T12:10:00+09:00".into())),
                        ("jb_attempts", Json::Int(2)),
                        ("extra", Json::Int(9)),
                    ]),
                ),
                ("2", obj(vec![("reason", Json::Str("no until".into()))])),
                ("3", Json::Str("notdict".into())),
                (
                    "4",
                    obj(vec![
                        ("until", Json::Str("2026-11-06T13:00:00+09:00".into())),
                        ("jb_attempts", Json::Bool(true)),
                    ]),
                ),
                (
                    "5",
                    obj(vec![
                        ("until", Json::Str("2026-11-06T13:00:00+09:00".into())),
                        ("jb_attempts", Json::Int(0)),
                    ]),
                ),
                (
                    "6",
                    obj(vec![
                        ("until", Json::Str("2026-11-06T13:00:00+09:00".into())),
                        ("reason", Json::Int(5)),
                    ]),
                ),
            ]),
        )]);
        let users = clean_state(&raw);
        assert_eq!(users.len(), 4);
        let e1 = &users["1"];
        assert_eq!(e1.until, "2026-11-06T13:00:00+09:00");
        assert_eq!(e1.reason, "r");
        assert_eq!(e1.jb_attempts, Some(2));
        assert_eq!(e1.jb_next.as_deref(), Some("2026-11-06T12:10:00+09:00"));
        // bool の jb_attempts は int 扱いで 1、0 は落とす
        assert_eq!(users["4"].jb_attempts, Some(1));
        assert_eq!(users["4"].reason, "");
        assert_eq!(users["5"].jb_attempts, None);
        // 数値の reason は文字列化
        assert_eq!(users["6"].reason, "5");
        // 壊れた入力は空
        assert!(clean_state(&Json::Null).is_empty());
        assert!(clean_state(&Json::Arr(vec![])).is_empty());
        // from_json 経由でも同じ
        let store = PrisonStore::from_json(&raw);
        assert_eq!(store.users.len(), 4);
    }
}
