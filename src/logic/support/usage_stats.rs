//! 管理者向けの利用統計（総量カウンタ）の集計部。
//! 元: core/support/usage_stats/usage_stats.py
//!
//! 「Bot 全体で何がどれだけ使われたか」の総量だけを持つ（ユーザ単位の
//! 内訳は保持しない）。保存形式（JSON の形）は型として再現し、記録時の
//! 集計（総量・日別・時間別への加算と保持期間の間引き）と表示用の集計
//! （top_items / share_percent / format_top_lines）を移植する。
//! ファイルへの書き出し（flush）と既定ストアの管理は対象外。
//!
//! Python 版との差分:
//! - 時刻は datetime の代わりに Unix 秒で受け、JST（UTC+9 固定）へ変換する。
//! - _clean_daily / _clean_hourly は Python 版だと数値化できない文字列で
//!   例外になるが、Rust 版は 0 に倒す（防御的な差分）。
//! - clean_counts の数値文字列は ASCII／全角の10進数字のみを受ける
//!   （Python の str.isdigit + int() は他の Unicode 数字も受ける）。

use std::collections::BTreeMap;

/// JST は UTC+9 固定（夏時間なし）。
pub const JST_OFFSET_SECONDS: i64 = 9 * 3600;

pub const DAILY_KEEP_DAYS: i64 = 7;
pub const HOURLY_KEEP_HOURS: i64 = 48;
pub const FLUSH_EVERY_EVENTS: u64 = 100;
pub const FLUSH_INTERVAL_SECONDS: f64 = 300.0;

/// 日別／時間別バケット（保存形式の {"commands": n, "actions": n}）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bucket {
    pub commands: i64,
    pub actions: i64,
}

/// 利用統計データ（保存 JSON の形をそのまま型にしたもの）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageData {
    pub started_at: String,
    pub commands: BTreeMap<String, i64>,
    pub actions: BTreeMap<String, i64>,
    pub daily: BTreeMap<String, Bucket>,
    pub hourly: BTreeMap<String, Bucket>,
}

/// 読み込み時の掃除対象になる生の値（JSON の値の型再現）。
#[derive(Debug, Clone, PartialEq)]
pub enum RawValue {
    Int(i64),
    Bool(bool),
    Str(String),
    Float(f64),
    Null,
    Other,
}

/// 10進数字だけの文字列を数値化する（全角数字も受ける）。
fn parse_digit_string(text: &str) -> Option<i64> {
    if text.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for ch in text.chars() {
        let digit = if ch.is_ascii_digit() {
            ch as i64 - '0' as i64
        } else if ('０'..='９').contains(&ch) {
            ch as i64 - '０' as i64
        } else {
            return None;
        };
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    Some(value)
}

/// _clean_counts: 整数と数字文字列だけを残す（bool は Python では int 扱い）。
pub fn clean_counts(raw: &[(String, RawValue)]) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (key, value) in raw {
        let cleaned = match value {
            RawValue::Int(v) => Some(*v),
            RawValue::Bool(b) => Some(*b as i64),
            RawValue::Str(s) => parse_digit_string(s),
            _ => None,
        };
        if let Some(v) = cleaned {
            out.insert(key.clone(), v);
        }
    }
    out
}

/// バケット内の生カウントを int 化する（falsy は 0、文字列は数値化）。
fn clean_bucket_value(value: Option<&RawValue>) -> i64 {
    match value {
        None | Some(RawValue::Null) => 0,
        Some(RawValue::Int(v)) => *v,
        Some(RawValue::Bool(b)) => *b as i64,
        Some(RawValue::Float(f)) => *f as i64,
        Some(RawValue::Str(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0
            } else {
                t.parse::<i64>().unwrap_or(0)
            }
        }
        Some(RawValue::Other) => 0,
    }
}

/// 生バケット（{"commands": 生値, "actions": 生値}）を Bucket に掃除する。
pub fn clean_bucket(raw: &[(String, RawValue)]) -> Bucket {
    let get = |name: &str| raw.iter().find(|(k, _)| k == name).map(|(_, v)| v);
    Bucket {
        commands: clean_bucket_value(get("commands")),
        actions: clean_bucket_value(get("actions")),
    }
}

/// 生バケット1件（{"commands": 生値, "actions": 生値} の組リスト）。
pub type RawBucket = Vec<(String, RawValue)>;

/// _clean_daily / _clean_hourly: バケット dict の集合を掃除する。
pub fn clean_buckets(raw: &[(String, RawBucket)]) -> BTreeMap<String, Bucket> {
    raw.iter()
        .map(|(key, bucket)| (key.clone(), clean_bucket(bucket)))
        .collect()
}

// ---------------------------------------------------------------- 日時変換

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year as i32, month, day)
}

/// Unix 秒 → JST の (年月日, 時, 分, 秒)。
fn jst_parts(unix_seconds: i64) -> ((i32, u32, u32), u32, u32, u32) {
    let jst = unix_seconds + JST_OFFSET_SECONDS;
    let days = jst.div_euclid(86400);
    let secs = jst.rem_euclid(86400);
    (
        civil_from_days(days),
        (secs / 3600) as u32,
        ((secs % 3600) / 60) as u32,
        (secs % 60) as u32,
    )
}

fn date_key(unix_seconds: i64) -> String {
    let ((y, m, d), _, _, _) = jst_parts(unix_seconds);
    format!("{y:04}-{m:02}-{d:02}")
}

fn hour_key(unix_seconds: i64) -> String {
    let ((y, m, d), h, _, _) = jst_parts(unix_seconds);
    format!("{y:04}-{m:02}-{d:02}T{h:02}")
}

/// JST の ISO 表記（Python 版 datetime.isoformat の秒精度）。
pub fn jst_isoformat(unix_seconds: i64) -> String {
    let ((y, m, d), h, min, s) = jst_parts(unix_seconds);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}+09:00")
}

// ---------------------------------------------------------------- ストア集計

/// 総量カウンタの保持と集計（メモリ主体。保存は対象外）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageStats {
    pub data: UsageData,
    /// 前回 flush からの変更件数（flush 判定用に Python 版と同じく数える）。
    pub dirty: u64,
}

impl UsageStats {
    /// 空データで作る（started_at は now の JST 表記）。
    pub fn new(now_unix: i64) -> Self {
        Self {
            data: UsageData {
                started_at: jst_isoformat(now_unix),
                commands: BTreeMap::new(),
                actions: BTreeMap::new(),
                daily: BTreeMap::new(),
                hourly: BTreeMap::new(),
            },
            dirty: 0,
        }
    }

    /// 掃除済みのデータから作る（読み込み側の入口）。
    pub fn from_data(data: UsageData) -> Self {
        Self { data, dirty: 0 }
    }

    fn record(&mut self, is_action: bool, key: &str, now_unix: i64) {
        if key.is_empty() {
            return;
        }
        let totals = if is_action {
            &mut self.data.actions
        } else {
            &mut self.data.commands
        };
        *totals.entry(key.to_string()).or_insert(0) += 1;

        // 日別は直近 DAILY_KEEP_DAYS 日分だけ残す（古い日付を間引く）。
        let day = date_key(now_unix);
        let entry = self.data.daily.entry(day).or_default();
        if is_action {
            entry.actions += 1;
        } else {
            entry.commands += 1;
        }
        let daily_cutoff = date_key(now_unix - (DAILY_KEEP_DAYS - 1) * 86400);
        self.data
            .daily
            .retain(|d, _| d.as_str() >= daily_cutoff.as_str());

        // 時間別（JST の "YYYY-MM-DDTHH"）も数え、直近分だけ残す。
        let hour = hour_key(now_unix);
        let hentry = self.data.hourly.entry(hour).or_default();
        if is_action {
            hentry.actions += 1;
        } else {
            hentry.commands += 1;
        }
        let hourly_cutoff = hour_key(now_unix - (HOURLY_KEEP_HOURS - 1) * 3600);
        self.data
            .hourly
            .retain(|h, _| h.as_str() >= hourly_cutoff.as_str());

        self.dirty += 1;
    }

    /// コマンド呼び出しを1回分記録する（キーは `!logs` / `/vc` 形式）。
    pub fn record_command(&mut self, name: &str, now_unix: i64) {
        self.record(false, name, now_unix);
    }

    /// アクション実行を1回分記録する（キーは action id）。
    pub fn record_action(&mut self, action_id: &str, now_unix: i64) {
        self.record(true, action_id, now_unix);
    }

    /// カウンタを初期化する（集計開始日時も現在に更新）。
    pub fn reset(&mut self, now_unix: i64) {
        *self = Self::new(now_unix);
    }

    /// flush が必要か（Python 版 _maybe_flush の判定）。
    pub fn needs_flush(&self, seconds_since_last_flush: f64) -> bool {
        self.dirty >= FLUSH_EVERY_EVENTS
            || (self.dirty > 0 && seconds_since_last_flush >= FLUSH_INTERVAL_SECONDS)
    }
}

/// (キー, 回数) を回数の多い順に返す（同数はキー順で安定させる）。
pub fn top_items(counts: &BTreeMap<String, i64>, limit: usize) -> Vec<(String, i64)> {
    let mut items: Vec<(String, i64)> = counts.iter().map(|(k, v)| (k.clone(), *v)).collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(limit);
    items
}

/// 全体に占める割合（%）。total が 0 のときは 0.0。
pub fn share_percent(count: i64, total: i64) -> f64 {
    if total <= 0 {
        0.0
    } else {
        count as f64 * 100.0 / total as f64
    }
}

/// キーから表示ラベルを引く関数（format_top_lines の label_for 引数）。
pub type LabelFor<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// トップ N を「順位. キー（ラベル） — 回数 (割合%)」の行テキストにする。
pub fn format_top_lines(
    counts: &BTreeMap<String, i64>,
    limit: usize,
    label_for: Option<&LabelFor<'_>>,
) -> String {
    let total: i64 = counts.values().sum();
    if total <= 0 {
        return "（まだ記録がありません）".to_string();
    }
    let mut lines = Vec::new();
    for (rank, (key, count)) in top_items(counts, limit).into_iter().enumerate() {
        let label = match label_for {
            Some(f) => match f(&key) {
                Some(found) if !found.is_empty() => format!("（{found}）"),
                _ => String::new(),
            },
            None => String::new(),
        };
        lines.push(format!(
            "{}. `{key}`{label} — {count}回 ({:.1}%)",
            rank + 1,
            share_percent(count, total)
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-04 12:00 JST の Unix 秒。
    const NOW: i64 = 1796353200; // 2026-12-04T03:00:00Z = 12:00 JST
    /// 2026-11-01 00:00 JST の Unix 秒。
    const NOV1: i64 = 1793458800; // 2026-10-31T15:00:00Z = 11-01 00:00 JST

    #[test]
    fn jst_keys_match_python_oracle() {
        // Python: _today_key(2026-12-04T15:30Z) = "2026-12-05"（JST 翌日）。
        let utc_1530 = 1796398200; // 2026-12-04T15:30:00Z
        assert_eq!(date_key(utc_1530), "2026-12-05");
        assert_eq!(hour_key(utc_1530), "2026-12-05T00");
        assert_eq!(jst_isoformat(utc_1530 + 40), "2026-12-05T00:30:40+09:00");
        assert_eq!(date_key(NOW), "2026-12-04");
        assert_eq!(hour_key(NOW), "2026-12-04T12");
    }

    #[test]
    fn record_matches_python_oracle() {
        // Python 原本 UsageStatsStore._record の実行結果。
        let mut stats = UsageStats::new(NOV1);
        assert_eq!(stats.data.started_at, "2026-11-01T00:00:00+09:00");
        stats.record_command("!logs", NOW);
        stats.record_command("!logs", NOW);
        stats.record_action("game:dice", NOW);
        assert_eq!(stats.data.commands.get("!logs"), Some(&2));
        assert_eq!(stats.data.actions.get("game:dice"), Some(&1));
        assert_eq!(
            stats.data.daily.get("2026-12-04"),
            Some(&Bucket {
                commands: 2,
                actions: 1
            })
        );
        assert_eq!(
            stats.data.hourly.get("2026-12-04T12"),
            Some(&Bucket {
                commands: 2,
                actions: 1
            })
        );
        assert_eq!(stats.dirty, 3);
        // 空キーは記録しない。
        stats.record_command("", NOW);
        assert_eq!(stats.dirty, 3);
    }

    #[test]
    fn record_pruning_uses_record_time() {
        // 新しい日を記録した後に古い日を記録しても、未来側は間引かれない
        // （間引きの cutoff は記録した時刻基準。Python 原本で確認済み）。
        let mut stats = UsageStats::new(NOV1);
        stats.record_command("!a", NOW + 11 * 3600 + 59 * 60); // 2026-12-04 23:59 JST
        stats.record_command("!b", NOV1);
        assert!(stats.data.daily.contains_key("2026-12-04"));
        assert!(stats.data.daily.contains_key("2026-11-01"));
        // 保持期間を超えた古い日は、新しい記録のタイミングで間引かれる。
        stats.record_command("!c", NOW + 8 * 86400); // 2026-12-12
        assert!(!stats.data.daily.contains_key("2026-11-01"));
        assert!(!stats.data.daily.contains_key("2026-12-04"));
        assert!(stats.data.daily.contains_key("2026-12-12"));
        // 時間別も 48 時間を超えた分は消える。
        assert!(stats
            .data
            .hourly
            .keys()
            .all(|h| h.as_str() >= "2026-12-10T13"));
    }

    #[test]
    fn clean_matches_python_oracle() {
        let raw = vec![
            ("a".to_string(), RawValue::Int(3)),
            ("b".to_string(), RawValue::Str("12".to_string())),
            ("c".to_string(), RawValue::Str("-3".to_string())),
            ("d".to_string(), RawValue::Float(2.5)),
            ("e".to_string(), RawValue::Bool(true)),
            ("f".to_string(), RawValue::Str("x".to_string())),
        ];
        let cleaned = clean_counts(&raw);
        assert_eq!(cleaned.get("a"), Some(&3));
        assert_eq!(cleaned.get("b"), Some(&12));
        assert_eq!(cleaned.get("e"), Some(&1));
        assert!(!cleaned.contains_key("c"));
        assert!(!cleaned.contains_key("d"));
        assert!(!cleaned.contains_key("f"));

        let buckets = clean_buckets(&[
            (
                "2026-01-01".to_string(),
                vec![
                    ("commands".to_string(), RawValue::Str("5".to_string())),
                    ("actions".to_string(), RawValue::Int(2)),
                ],
            ),
            (
                "2026-01-02".to_string(),
                vec![("commands".to_string(), RawValue::Int(1))],
            ),
        ]);
        assert_eq!(
            buckets.get("2026-01-01"),
            Some(&Bucket {
                commands: 5,
                actions: 2
            })
        );
        assert_eq!(
            buckets.get("2026-01-02"),
            Some(&Bucket {
                commands: 1,
                actions: 0
            })
        );
        let hourly = clean_bucket(&[
            ("commands".to_string(), RawValue::Null),
            ("actions".to_string(), RawValue::Int(3)),
        ]);
        assert_eq!(
            hourly,
            Bucket {
                commands: 0,
                actions: 3
            }
        );
    }

    #[test]
    fn top_and_format_match_python_oracle() {
        let mut counts = BTreeMap::new();
        counts.insert("b".to_string(), 2);
        counts.insert("a".to_string(), 2);
        counts.insert("c".to_string(), 5);
        assert_eq!(
            top_items(&counts, 2),
            vec![("c".to_string(), 5), ("a".to_string(), 2)]
        );
        assert!((share_percent(1, 3) - 33.333333333333336).abs() < 1e-12);
        assert_eq!(share_percent(1, 0), 0.0);

        let mut display = BTreeMap::new();
        display.insert("!logs".to_string(), 3);
        display.insert("/vc".to_string(), 1);
        assert_eq!(
            format_top_lines(&display, 10, None),
            "1. `!logs` — 3回 (75.0%)\n2. `/vc` — 1回 (25.0%)"
        );
        assert_eq!(
            format_top_lines(&BTreeMap::new(), 10, None),
            "（まだ記録がありません）"
        );
        // ラベル付き。
        let label = |key: &str| {
            if key == "!logs" {
                Some("ログ".to_string())
            } else {
                None
            }
        };
        assert_eq!(
            format_top_lines(&display, 10, Some(&label)),
            "1. `!logs`（ログ） — 3回 (75.0%)\n2. `/vc` — 1回 (25.0%)"
        );
    }

    #[test]
    fn reset_clears() {
        let mut stats = UsageStats::new(NOV1);
        stats.record_command("!logs", NOW);
        stats.reset(NOW);
        assert!(stats.data.commands.is_empty());
        assert_eq!(stats.data.started_at, "2026-12-04T12:00:00+09:00");
        assert_eq!(stats.dirty, 0);
    }
}
