//! サーバー対抗ランキングの期間集計とスコア計算。
//! 元: core/general/server_ranking/scoring.py ＋ board.py の集計部
//!
//! 入力はサーバー分析ストアのスナップショット（days は
//! "YYYY-MM-DD" → {messages, users{uid:件数}, vc_seconds{uid:秒}}）。
//! スコアは発言・VC・活動人数の複合 pt で、重みとキャップは内部定数のみ。
//! キャップは「1日あたり」に掛ける。
//!
//! - 発言: 1件 = 1pt（上限 10,000件/日）
//! - VC: 延べ1分 = 1pt（上限 6,000分/日）
//! - 活動人数: distinct ユーザー 1人 = 5pt（上限 300人/日）
//!
//! board.py の盤面描画（PNG）は画像のため対象外。ここでは盤面が使う
//! テキスト集計（pt 表示・内訳行・バー比率）までを移植する。
//!
//! Python 版との差分: Python は dict の値を `_as_int` で緩く変換するが、
//! Rust 版は型付き（i64）で受ける。日付キーの解釈は fromisoformat に合わせ
//! "YYYY-MM-DD" と "YYYYMMDD" の両形式を受ける。

use std::collections::{BTreeMap, BTreeSet};

/// 期間キー（Python 版 `PERIODS`）。
pub const PERIODS: [&str; 3] = ["today", "week", "month"];

/// スコアの重み（内部値）。
pub const MESSAGE_WEIGHT: i64 = 1;
pub const VC_MINUTE_WEIGHT: i64 = 1;
pub const ACTIVE_WEIGHT: i64 = 5;

/// 1日あたりの材料キャップ（内部値）。
pub const MESSAGE_CAP_PER_DAY: i64 = 10_000;
pub const VC_MINUTES_CAP_PER_DAY: i64 = 6_000;
pub const ACTIVE_CAP_PER_DAY: i64 = 300;

pub const PAGE_SIZE: usize = 10;

/// 期間キー → 日数。未知の期間は "today"（1日）に倒す（Python 版の .get 既定）。
pub fn period_days(period: &str) -> i64 {
    match period {
        "week" => 7,
        "month" => 30,
        _ => 1,
    }
}

/// 期間キー → 表示ラベル。未知の期間は「今日」。
pub fn period_label(period: &str) -> &'static str {
    match period {
        "week" => "7日",
        "month" => "30日",
        _ => "今日",
    }
}

/// 暦日（JST の暦日ベース）。序数（1970-01-01 起点の日数）で比較・減算する。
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

    /// "YYYY-MM-DD" / "YYYYMMDD" を解釈する。解釈できなければ None。
    pub fn parse(text: &str) -> Option<Self> {
        let digits: String = text.chars().filter(|c| *c != '-').collect();
        if digits.len() != 8 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let year: i32 = digits[0..4].parse().ok()?;
        let month: u32 = digits[4..6].parse().ok()?;
        let day: u32 = digits[6..8].parse().ok()?;
        if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// 1970-01-01 を 0 とする日数（Howard Hinnant の civil 変換）。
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
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// 1日分の活動データ（スナップショットの days の値）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayActivity {
    pub messages: i64,
    pub users: BTreeMap<String, i64>,
    pub vc_seconds: BTreeMap<String, i64>,
}

/// 1ギルド分のスナップショット（guild_snapshot の days 部分）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildSnapshot {
    pub days: BTreeMap<String, DayActivity>,
}

/// 期間集計の結果（Python 版 aggregate_guild の戻り dict）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuildAggregate {
    pub points: i64,
    pub messages: i64,
    pub vc_seconds: i64,
    pub actives: i64,
}

/// 1日分の集計から (発言数, VC秒数, 活動ユーザーID集合) を取り出す。
fn day_activity(day: &DayActivity) -> (i64, i64, BTreeSet<String>) {
    let messages = day.messages.max(0);
    let vc_seconds: i64 = day.vc_seconds.values().map(|v| (*v).max(0)).sum();
    let mut active_ids: BTreeSet<String> = day.users.keys().cloned().collect();
    active_ids.extend(day.vc_seconds.keys().cloned());
    (messages, vc_seconds, active_ids)
}

/// 1日分の pt（材料ごとにキャップを掛けてから重み付けする）。
fn day_points(messages: i64, vc_seconds: i64, active_count: i64) -> i64 {
    let vc_minutes = vc_seconds / 60;
    messages.min(MESSAGE_CAP_PER_DAY) * MESSAGE_WEIGHT
        + vc_minutes.min(VC_MINUTES_CAP_PER_DAY) * VC_MINUTE_WEIGHT
        + active_count.min(ACTIVE_CAP_PER_DAY) * ACTIVE_WEIGHT
}

/// 1ギルド分の期間集計を返す。
///
/// messages / vc_seconds / actives は表示用の実績値（キャップ前の生値、
/// actives は期間を通した distinct 人数）、points だけキャップ適用後の
/// スコア。期間外の日と未来の日は数えない。
pub fn aggregate_guild(snapshot: &GuildSnapshot, period: &str, today: Date) -> GuildAggregate {
    let days = period_days(period);
    let start = today.add_days(-(days - 1));
    let mut points = 0i64;
    let mut messages_total = 0i64;
    let mut vc_total = 0i64;
    let mut active_union: BTreeSet<String> = BTreeSet::new();
    for (key, day) in &snapshot.days {
        let Some(day_date) = Date::parse(key) else {
            continue;
        };
        if day_date < start || day_date > today {
            continue;
        }
        let (messages, vc_seconds, active_ids) = day_activity(day);
        points += day_points(messages, vc_seconds, active_ids.len() as i64);
        messages_total += messages;
        vc_total += vc_seconds;
        active_union.extend(active_ids);
    }
    GuildAggregate {
        points,
        messages: messages_total,
        vc_seconds: vc_total,
        actives: active_union.len() as i64,
    }
}

/// ランキングの1行（Python 版 build_rows の戻り dict）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankingRow {
    pub guild_id: i64,
    pub points: i64,
    pub messages: i64,
    pub vc_seconds: i64,
    pub actives: i64,
    pub rank: usize,
}

/// 全ギルド分のランキング行を作る（pt 降順、同点は発言数→ギルドIDで安定化）。
///
/// snapshots は (ギルドID文字列, スナップショット)。IDとして解釈できない
/// ギルドと、opted_out に含まれるギルド、pt が 0 のギルドは載せない。
pub fn build_rows(
    snapshots: &[(String, GuildSnapshot)],
    period: &str,
    today: Date,
    opted_out: &[String],
) -> Vec<RankingRow> {
    let excluded: BTreeSet<i64> = opted_out
        .iter()
        .filter_map(|raw| raw.trim().parse::<i64>().ok())
        .collect();
    let mut rows: Vec<RankingRow> = Vec::new();
    for (raw_id, snapshot) in snapshots {
        let Ok(guild_id) = raw_id.trim().parse::<i64>() else {
            continue;
        };
        if excluded.contains(&guild_id) {
            continue;
        }
        let agg = aggregate_guild(snapshot, period, today);
        if agg.points <= 0 {
            continue;
        }
        rows.push(RankingRow {
            guild_id,
            points: agg.points,
            messages: agg.messages,
            vc_seconds: agg.vc_seconds,
            actives: agg.actives,
            rank: 0,
        });
    }
    rows.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then_with(|| b.messages.cmp(&a.messages))
            .then_with(|| a.guild_id.cmp(&b.guild_id))
    });
    for (i, row) in rows.iter_mut().enumerate() {
        row.rank = i + 1;
    }
    rows
}

/// (そのページの行, 総ページ数, 補正後ページ) を返す。
pub fn paginate(rows: &[RankingRow], page: i64, per_page: usize) -> (&[RankingRow], usize, usize) {
    let per_page = if per_page == 0 { PAGE_SIZE } else { per_page };
    let total_pages = rows.len().div_ceil(per_page);
    let total_pages = total_pages.max(1);
    let page = page.clamp(0, (total_pages - 1) as i64) as usize;
    let start = page * per_page;
    let end = (start + per_page).min(rows.len());
    (&rows[start..end], total_pages, page)
}

/// 自ギルドの行を返す。圏外（未掲載）は None。
pub fn find_row(rows: &[RankingRow], guild_id: i64) -> Option<&RankingRow> {
    rows.iter().find(|row| row.guild_id == guild_id)
}

/// ライバル情報: 自ギルドの順位・真上のギルド・その差（pt）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RivalInfo {
    pub rank: usize,
    pub above_guild_id: Option<i64>,
    pub gap: i64,
    pub points: i64,
}

/// 1位のときは above_guild_id=None / gap=0。圏外は None を返す。
pub fn rival_info(rows: &[RankingRow], guild_id: i64) -> Option<RivalInfo> {
    let me = find_row(rows, guild_id)?;
    if me.rank == 1 {
        return Some(RivalInfo {
            rank: 1,
            above_guild_id: None,
            gap: 0,
            points: me.points,
        });
    }
    let above = &rows[me.rank - 2];
    Some(RivalInfo {
        rank: me.rank,
        above_guild_id: Some(above.guild_id),
        gap: above.points - me.points,
        points: me.points,
    })
}

/// VC 延べ時間の表示（例: 8時間47分 / 45分 / 0分）。
pub fn format_vc(seconds: i64) -> String {
    let total_minutes = seconds.max(0) / 60;
    let (hours, minutes) = (total_minutes / 60, total_minutes % 60);
    if hours > 0 {
        format!("{hours}時間{minutes}分")
    } else {
        format!("{minutes}分")
    }
}

/// 盤面の内訳行用の短い VC 表示（例: 89h / 45m / 0m）。
pub fn format_vc_compact(seconds: i64) -> String {
    let total_minutes = seconds.max(0) / 60;
    let (hours, minutes) = (total_minutes / 60, total_minutes % 60);
    if hours > 0 {
        format!("{hours}h")
    } else {
        format!("{minutes}m")
    }
}

/// 数値のカンマ区切り（Python 版 f"{n:,}"）。
pub fn thousands(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// board.py の集計部: 盤面1行分の (pt 表示, 内訳行, 首位比バー) を作る。
///
/// bar は首位 pt に対する比率（top_points が 0 のときは None）。
pub fn board_row_text(row: &RankingRow, top_points: i64) -> (String, String, Option<f64>) {
    let value = format!("{} pt", thousands(row.points));
    let sub = format!(
        "{}人・{}発言・VC{}",
        thousands(row.actives),
        thousands(row.messages),
        format_vc_compact(row.vc_seconds)
    );
    let bar = if top_points != 0 {
        Some(row.points as f64 / top_points as f64)
    } else {
        None
    };
    (value, sub, bar)
}

/// board.py の集計部: 盤面タイトル（期間ラベル付き）。
pub fn board_title(period: &str) -> String {
    format!("サーバー対抗ランキング｜{}", period_label(period))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(messages: i64, users: &[(&str, i64)], vc: &[(&str, i64)]) -> DayActivity {
        DayActivity {
            messages,
            users: users.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            vc_seconds: vc.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        }
    }

    fn sample_snapshot() -> GuildSnapshot {
        let mut days = BTreeMap::new();
        days.insert(
            "2026-12-01".to_string(),
            day(
                120,
                &[("11", 50), ("22", 70)],
                &[("11", 3600), ("33", 1800)],
            ),
        );
        days.insert(
            "2026-12-03".to_string(),
            day(20000, &[("11", 10)], &[("44", 400000)]),
        );
        days.insert("2026-11-01".to_string(), day(999, &[("55", 1)], &[]));
        days.insert("bad-key".to_string(), day(5, &[], &[]));
        days.insert("2026-12-04".to_string(), day(7, &[], &[("22", 59)]));
        GuildSnapshot { days }
    }

    #[test]
    fn date_parse_and_ordinal_roundtrip() {
        let d = Date::parse("2026-12-04").unwrap();
        assert_eq!(d, Date::new(2026, 12, 4));
        assert_eq!(Date::parse("20261204"), Some(d));
        assert_eq!(Date::from_ordinal(d.ordinal()), d);
        assert_eq!(d.add_days(-6), Date::new(2026, 11, 28));
        assert!(Date::parse("2026-13-01").is_none());
        assert!(Date::parse("bad-key").is_none());
        assert!(Date::parse("2026-02-29").is_none());
        assert!(Date::parse("2024-02-29").is_some());
    }

    #[test]
    fn aggregate_matches_python_oracle() {
        // Python 原本 aggregate_guild の実行結果（2026-12-04 時点の today 固定）。
        let snap = sample_snapshot();
        let today = Date::new(2026, 12, 4);
        let today_agg = aggregate_guild(&snap, "today", today);
        assert_eq!(
            today_agg,
            GuildAggregate {
                points: 12,
                messages: 7,
                vc_seconds: 59,
                actives: 1
            }
        );
        let week = aggregate_guild(&snap, "week", today);
        assert_eq!(
            week,
            GuildAggregate {
                points: 16247,
                messages: 20127,
                vc_seconds: 405459,
                actives: 4
            }
        );
        // month も対象日が同じ範囲に収まるため week と同値（原本どおり）。
        assert_eq!(aggregate_guild(&snap, "month", today), week);
        // 未知の期間は today 扱い。
        assert_eq!(aggregate_guild(&snap, "bogus", today), today_agg);
    }

    #[test]
    fn aggregate_caps_apply_per_day() {
        // 発言 20000件/日 → 10000 でキャップ、VC 400000秒 → 6666分 → 6000 でキャップ。
        let mut days = BTreeMap::new();
        days.insert(
            "2026-12-04".to_string(),
            day(20000, &[("1", 1)], &[("1", 400000)]),
        );
        let agg = aggregate_guild(&GuildSnapshot { days }, "today", Date::new(2026, 12, 4));
        assert_eq!(agg.points, 10000 + 6000 + 5);
        // 生値はキャップ前のまま。
        assert_eq!(agg.messages, 20000);
        assert_eq!(agg.vc_seconds, 400000);
    }

    #[test]
    fn build_rows_matches_python_oracle() {
        let snap = sample_snapshot();
        let mut small_days = BTreeMap::new();
        small_days.insert("2026-12-04".to_string(), day(3, &[("1", 3)], &[]));
        let small = GuildSnapshot { days: small_days };
        let snapshots = vec![
            ("100".to_string(), snap.clone()),
            ("50".to_string(), snap),
            ("abc".to_string(), small.clone()),
            ("200".to_string(), small),
        ];
        let opted = vec!["50".to_string(), "x".to_string()];
        let rows = build_rows(&snapshots, "week", Date::new(2026, 12, 4), &opted);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].guild_id, 100);
        assert_eq!(rows[0].points, 16247);
        assert_eq!(rows[0].rank, 1);
        assert_eq!(rows[1].guild_id, 200);
        assert_eq!(rows[1].points, 8);
        assert_eq!(rows[1].rank, 2);
    }

    #[test]
    fn paginate_and_rival_match_python_oracle() {
        let rows = vec![
            RankingRow {
                guild_id: 100,
                points: 16247,
                messages: 20127,
                vc_seconds: 405459,
                actives: 4,
                rank: 1,
            },
            RankingRow {
                guild_id: 200,
                points: 8,
                messages: 3,
                vc_seconds: 0,
                actives: 1,
                rank: 2,
            },
        ];
        // page=5 は総ページ数 1 に補正され 0 になる（原本どおり）。
        let (page_rows, total, page) = paginate(&rows, 5, PAGE_SIZE);
        assert_eq!(page_rows.len(), 2);
        assert_eq!((total, page), (1, 0));
        let (empty, total, page) = paginate(&[], 0, PAGE_SIZE);
        assert!(empty.is_empty());
        assert_eq!((total, page), (1, 0));

        let top = rival_info(&rows, 100).unwrap();
        assert_eq!(
            top,
            RivalInfo {
                rank: 1,
                above_guild_id: None,
                gap: 0,
                points: 16247
            }
        );
        let second = rival_info(&rows, 200).unwrap();
        assert_eq!(second.above_guild_id, Some(100));
        assert_eq!(second.gap, 16239);
        assert!(rival_info(&rows, 999).is_none());
        assert!(find_row(&rows, 999).is_none());
    }

    #[test]
    fn format_vc_matches_python_oracle() {
        assert_eq!(format_vc(5279), "1時間27分");
        assert_eq!(format_vc(2700), "45分");
        assert_eq!(format_vc(0), "0分");
        assert_eq!(format_vc(-5), "0分");
        assert_eq!(format_vc_compact(644400), "179h");
        assert_eq!(format_vc_compact(2700), "45m");
    }

    #[test]
    fn board_text_aggregation() {
        let row = RankingRow {
            guild_id: 100,
            points: 16247,
            messages: 20127,
            vc_seconds: 405459,
            actives: 4,
            rank: 1,
        };
        let (value, sub, bar) = board_row_text(&row, 16247);
        assert_eq!(value, "16,247 pt");
        assert_eq!(sub, "4人・20,127発言・VC112h");
        assert_eq!(bar, Some(1.0));
        assert_eq!(board_row_text(&row, 0).2, None);
        assert_eq!(board_title("week"), "サーバー対抗ランキング｜7日");
        assert_eq!(board_title("bogus"), "サーバー対抗ランキング｜今日");
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(1234567), "1,234,567");
    }
}
