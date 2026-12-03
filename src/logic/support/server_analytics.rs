//! サーバー分析の集計計算（純関数・表示時にその場で計算）。
//! 元: core/support/server_analytics/metrics.py
//!
//! 入力は store の guild_snapshot（{"started_at", "days"}）。保存形式とは
//! 独立させ、期間は終了日を含む直近 days 日（既定14日）で集計する。
//!
//! Python 版との差分:
//! - 日付は datetime.date の代わりに序数ベースの Date 型で表す。
//! - カウンタのキーは保存 JSON の形に合わせて文字列（ユーザーIDも文字列）。
//! - day の有無は recorded フラグで受ける（Python 版は dict の空判定）。

use std::collections::BTreeMap;

/// 暦日。序数（1970-01-01 起点）で加減算し、曜日は月=0 … 日=6。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    pub fn ordinal(self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (self.month as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    pub fn from_ordinal(z: i64) -> Self {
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
        Self {
            year: year as i32,
            month,
            day,
        }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_ordinal(self.ordinal() + days)
    }

    /// 曜日（月=0 … 日=6、Python の date.weekday() と同じ）。
    pub fn weekday(self) -> usize {
        (self.ordinal() + 3).rem_euclid(7) as usize
    }

    /// "YYYY-MM-DD" 表記（スナップショットのキー形式）。
    pub fn iso_key(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// 1日分の分析データ（store の day dict の型再現）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayData {
    pub messages: i64,
    pub users: BTreeMap<String, i64>,
    pub vc_seconds: BTreeMap<String, i64>,
    pub emojis: BTreeMap<String, i64>,
    pub reacted: BTreeMap<String, i64>,
    pub mentioned: BTreeMap<String, i64>,
    pub new_members: i64,
    /// 0時からの時間別発言数ヒストグラム。
    pub hours: Vec<i64>,
    /// 元の day dict が存在し空でなかったか（recorded_days の集計用）。
    pub recorded: bool,
}

/// ギルドのスナップショット（days 部分）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildSnapshot {
    pub days: BTreeMap<String, DayData>,
}

/// Overview 1枚分の集計結果。
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    pub start: Date,
    pub end: Date,
    pub total_messages: i64,
    pub active_users: usize,
    pub voice_seconds: i64,
    pub new_members: i64,
    /// (日付, 発言数) を古い順に並べた日次推移。
    pub daily: Vec<(Date, i64)>,
    pub top_users: Vec<(String, i64)>,
    pub top_emojis: Vec<(String, i64)>,
    pub top_reacted: Vec<(String, i64)>,
    pub top_mentioned: Vec<(String, i64)>,
    pub recorded_days: usize,
}

/// 対象期間に含まれる (日付, day) を古い順に返す（無い日は空データ）。
fn window(snapshot: &GuildSnapshot, end: Date, days: i64) -> Vec<(Date, DayData)> {
    let mut result = Vec::new();
    let mut offset = days - 1;
    while offset >= 0 {
        let day_date = end.add_days(-offset);
        let day = snapshot
            .days
            .get(&day_date.iso_key())
            .cloned()
            .unwrap_or_default();
        result.push((day_date, day));
        offset -= 1;
    }
    result
}

fn merge_counter(
    window: &[(Date, DayData)],
    pick: fn(&DayData) -> &BTreeMap<String, i64>,
) -> BTreeMap<String, i64> {
    let mut merged: BTreeMap<String, i64> = BTreeMap::new();
    for (_, day) in window {
        for (key, count) in pick(day) {
            *merged.entry(key.clone()).or_insert(0) += count;
        }
    }
    merged
}

/// 件数の多い順（同数はキー文字列順）で上位 limit 件。
fn top(counter: &BTreeMap<String, i64>, limit: usize) -> Vec<(String, i64)> {
    let mut items: Vec<(String, i64)> = counter.iter().map(|(k, v)| (k.clone(), *v)).collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(limit);
    items
}

/// 期間集計（既定は直近14日・トップ5件。Python 版 build_overview）。
pub fn build_overview(
    snapshot: &GuildSnapshot,
    end: Date,
    days: i64,
    top_limit: usize,
) -> Overview {
    let window = window(snapshot, end, days);
    let users = merge_counter(&window, |d| &d.users);
    Overview {
        start: end.add_days(-(days - 1)),
        end,
        total_messages: window.iter().map(|(_, day)| day.messages).sum(),
        active_users: users.len(),
        voice_seconds: window
            .iter()
            .map(|(_, day)| day.vc_seconds.values().sum::<i64>())
            .sum(),
        new_members: window.iter().map(|(_, day)| day.new_members).sum(),
        daily: window
            .iter()
            .map(|(day_date, day)| (*day_date, day.messages))
            .collect(),
        top_users: top(&users, top_limit),
        top_emojis: top(&merge_counter(&window, |d| &d.emojis), top_limit),
        top_reacted: top(&merge_counter(&window, |d| &d.reacted), top_limit),
        top_mentioned: top(&merge_counter(&window, |d| &d.mentioned), top_limit),
        recorded_days: window.iter().filter(|(_, day)| day.recorded).count(),
    }
}

/// 曜日（月=0 … 日=6）× 24時間の発言件数行列を返す。
///
/// 各日の hours ヒストグラムを、その日の曜日行へ合算する。
pub fn build_heatmap(snapshot: &GuildSnapshot, end: Date, days: i64) -> [[i64; 24]; 7] {
    let mut matrix = [[0i64; 24]; 7];
    for (day_date, day) in window(snapshot, end, days) {
        let row = &mut matrix[day_date.weekday()];
        for hour in 0..24 {
            if hour < day.hours.len() {
                row[hour] += day.hours[hour];
            }
        }
    }
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn day(
        messages: i64,
        users: &[(&str, i64)],
        vc: &[(&str, i64)],
        emojis: &[(&str, i64)],
        reacted: &[(&str, i64)],
        mentioned: &[(&str, i64)],
        new_members: i64,
        hours: &[i64],
    ) -> DayData {
        let map = |pairs: &[(&str, i64)]| {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect::<BTreeMap<_, _>>()
        };
        DayData {
            messages,
            users: map(users),
            vc_seconds: map(vc),
            emojis: map(emojis),
            reacted: map(reacted),
            mentioned: map(mentioned),
            new_members,
            hours: hours.to_vec(),
            recorded: true,
        }
    }

    fn sample_snapshot() -> GuildSnapshot {
        let mut days = BTreeMap::new();
        days.insert(
            "2026-11-30".to_string(),
            day(
                10,
                &[("11", 3), ("22", 1)],
                &[("11", 600)],
                &[("🎉", 2)],
                &[("11", 1)],
                &[("22", 4)],
                1,
                &[1, 0, 2],
            ),
        );
        days.insert(
            "2026-12-02".to_string(),
            day(
                5,
                &[("11", 2), ("33", 7)],
                &[("33", 120)],
                &[("🎉", 1), ("👍", 5)],
                &[("33", 9)],
                &[],
                0,
                &[0, 3],
            ),
        );
        days.insert(
            "2026-12-03".to_string(),
            day(1, &[], &[], &[], &[], &[], 2, &[]),
        );
        GuildSnapshot { days }
    }

    #[test]
    fn date_weekday_matches_python() {
        // Python date.weekday(): 2026-11-30 は月曜=0、12-02 は水曜=2、12-03 は木曜=3。
        assert_eq!(Date::new(2026, 11, 30).weekday(), 0);
        assert_eq!(Date::new(2026, 12, 2).weekday(), 2);
        assert_eq!(Date::new(2026, 12, 3).weekday(), 3);
        assert_eq!(Date::new(2026, 12, 3).add_days(-2), Date::new(2026, 12, 1));
        assert_eq!(Date::new(2026, 12, 1).iso_key(), "2026-12-01");
    }

    #[test]
    fn overview_matches_python_oracle() {
        // Python 原本 build_overview(end=2026-12-03, days=3) の実行結果。
        // 期間は 12-01..12-03 で、11-30 のデータは含まない。
        let overview = build_overview(&sample_snapshot(), Date::new(2026, 12, 3), 3, 5);
        assert_eq!(overview.start, Date::new(2026, 12, 1));
        assert_eq!(overview.end, Date::new(2026, 12, 3));
        assert_eq!(overview.total_messages, 6);
        assert_eq!(overview.active_users, 2);
        assert_eq!(overview.voice_seconds, 120);
        assert_eq!(overview.new_members, 2);
        assert_eq!(
            overview.daily,
            vec![
                (Date::new(2026, 12, 1), 0),
                (Date::new(2026, 12, 2), 5),
                (Date::new(2026, 12, 3), 1),
            ]
        );
        assert_eq!(
            overview.top_users,
            vec![("33".to_string(), 7), ("11".to_string(), 2)]
        );
        assert_eq!(
            overview.top_emojis,
            vec![("👍".to_string(), 5), ("🎉".to_string(), 1)]
        );
        assert_eq!(overview.top_reacted, vec![("33".to_string(), 9)]);
        assert!(overview.top_mentioned.is_empty());
        assert_eq!(overview.recorded_days, 2);
    }

    #[test]
    fn overview_wide_window_matches_python_oracle() {
        // days=14, top_limit=2: 11-30 も期間に入る。
        let overview = build_overview(&sample_snapshot(), Date::new(2026, 12, 3), 14, 2);
        assert_eq!(overview.start, Date::new(2026, 11, 20));
        assert_eq!(overview.total_messages, 16);
        assert_eq!(overview.recorded_days, 3);
        assert_eq!(overview.daily.len(), 14);
        assert_eq!(
            overview.top_users,
            vec![("33".to_string(), 7), ("11".to_string(), 5)]
        );
    }

    #[test]
    fn heatmap_matches_python_oracle() {
        // 期間3日では 12-02（水曜=2）の hours [0,3] だけが残る。
        let matrix = build_heatmap(&sample_snapshot(), Date::new(2026, 12, 3), 3);
        for (weekday, row) in matrix.iter().enumerate() {
            for (hour, count) in row.iter().enumerate() {
                let expected = if weekday == 2 && hour == 1 { 3 } else { 0 };
                assert_eq!(*count, expected, "weekday={weekday} hour={hour}");
            }
        }
        // 期間14日では 11-30（月曜=0）の [1,0,2] も合算される。
        let wide = build_heatmap(&sample_snapshot(), Date::new(2026, 12, 3), 14);
        assert_eq!(wide[0][0], 1);
        assert_eq!(wide[0][2], 2);
        assert_eq!(wide[2][1], 3);
    }

    #[test]
    fn top_ties_break_by_key_string() {
        // Python 版は str(キー) 順。同数なら "10" < "9"（文字列順）。
        let mut counter = BTreeMap::new();
        counter.insert("9".to_string(), 5);
        counter.insert("10".to_string(), 5);
        counter.insert("2".to_string(), 9);
        assert_eq!(
            top(&counter, 3),
            vec![
                ("2".to_string(), 9),
                ("10".to_string(), 5),
                ("9".to_string(), 5)
            ]
        );
    }
}
