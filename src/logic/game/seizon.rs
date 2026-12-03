//! 生存確認（fujo）の時間帯分析。
//! 元: core/game/seizon/analysis.py
//!
//! 本人の活動記録から「どの時間帯に検知されやすいか」を算出する純関数群。
//! 値は生の累計ではなく日単位統計からの平均: 暦日（JST）ごとに時間帯別の
//! 検知回数を数え、「検知のあった日数」で割る。
//! 窓は直近 ANALYSIS_WINDOW_DAYS 日のうち完了した暦日だけ（今日は除外）。
//! PNG 描画そのものは対象外だが、描画に必要なレイアウト計算
//! （y_max・棒の位置と高さ・色分け）は純関数として移植する。
//!
//! 時刻は UTC のエポックマイクロ秒（i64）で受け取る。

/// JST の UTC オフセット（秒）。
pub const JST_OFFSET_SECONDS: i64 = 9 * 3600;
pub const ANALYSIS_WINDOW_DAYS: i64 = 30;
pub const ANALYSIS_MIN_DAYS: usize = 3;

// 描画色（render_hourly_chart の定数）
pub const COLOR_BG: (u8, u8, u8) = (24, 26, 32);
pub const COLOR_FG: (u8, u8, u8) = (245, 245, 245);
pub const COLOR_SUB: (u8, u8, u8) = (170, 178, 190);
pub const COLOR_GRID: (u8, u8, u8) = (58, 63, 74);
pub const COLOR_BAR: (u8, u8, u8) = (46, 160, 113);
pub const COLOR_BAR_PEAK: (u8, u8, u8) = (241, 196, 15);
pub const CHART_WIDTH: u32 = 960;
pub const CHART_HEIGHT: u32 = 520;

const MICROS_PER_SEC: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86400 * MICROS_PER_SEC;

// ---------------------------------------------------------------------------
// 暦変換
// ---------------------------------------------------------------------------

/// 暦日（年・月・日）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

/// (年, 月, 日) → 1970-01-01 からの日数（Howard Hinnant のアルゴリズム）。
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 1970-01-01 からの日数 → (年, 月, 日)。
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl Date {
    pub fn to_days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn from_days(days: i64) -> Date {
        let (year, month, day) = civil_from_days(days);
        Date { year, month, day }
    }

    /// ISO 表記（YYYY-MM-DD）。
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// UTC エポックマイクロ秒を JST の (暦日, 時) に変換する。
fn jst_day_and_hour(epoch_micros: i64) -> (i64, u32) {
    let local = epoch_micros + JST_OFFSET_SECONDS * MICROS_PER_SEC;
    let days = local.div_euclid(MICROS_PER_DAY);
    let secs_of_day = local.rem_euclid(MICROS_PER_DAY) / MICROS_PER_SEC;
    (days, (secs_of_day / 3600) as u32)
}

// ---------------------------------------------------------------------------
// 記録の時刻解釈（_record_dt）
// ---------------------------------------------------------------------------

/// detected_at の表現。Python 版は文字列（ISO）か datetime を受け付ける。
#[derive(Debug, Clone, PartialEq)]
pub enum DetectedAt {
    /// ISO 文字列（fromisoformat で解釈する）。
    IsoText(String),
    /// datetime 相当（UTC エポックマイクロ秒）。
    EpochMicros(i64),
}

/// 活動記録1件（detected_at のみを保持する）。
#[derive(Debug, Clone, PartialEq)]
pub struct ActivityRecord {
    pub detected_at: Option<DetectedAt>,
}

/// 記録の時刻を UTC エポックマイクロ秒にする（_record_dt）。
/// 解釈できない文字列・欠落は None。オフセットなしは UTC とみなす。
pub fn record_timestamp_micros(record: &ActivityRecord) -> Option<i64> {
    match &record.detected_at {
        Some(DetectedAt::EpochMicros(micros)) => Some(*micros),
        Some(DetectedAt::IsoText(text)) => parse_iso_micros(&text.replace('Z', "+00:00")),
        None => None,
    }
}

/// fromisoformat 相当の解釈（YYYY-MM-DD[T| ]HH:MM[:SS[.任意桁]][±HH:MM[:SS]]）。
/// 小数部はマイクロ秒へ切り詰める（Python の fromisoformat と同じ）。
fn parse_iso_micros(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let mut i = 0usize;
    let take = |b: &[u8], i: &mut usize, n: usize| -> Option<i64> {
        if *i + n > b.len() || !b[*i..*i + n].iter().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mut v: i64 = 0;
        for k in 0..n {
            v = v * 10 + (b[*i + k] - b'0') as i64;
        }
        *i += n;
        Some(v)
    };
    let year = take(b, &mut i, 4)?;
    if b.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let month = take(b, &mut i, 2)? as u32;
    if b.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let day = take(b, &mut i, 2)? as u32;
    if b.get(i) != Some(&b'T') && b.get(i) != Some(&b' ') {
        return None;
    }
    i += 1;
    let hour = take(b, &mut i, 2)?;
    if b.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    let minute = take(b, &mut i, 2)?;
    let mut second = 0i64;
    let mut micros = 0i64;
    if b.get(i) == Some(&b':') {
        i += 1;
        second = take(b, &mut i, 2)?;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let frac = &text[start..i];
        if frac.is_empty() {
            return None;
        }
        let mut padded = frac.to_string();
        while padded.len() < 6 {
            padded.push('0');
        }
        padded.truncate(6);
        micros = padded.parse().ok()?;
    }
    let mut offset: i64 = 0;
    if i < b.len() {
        let sign = match b[i] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => return None,
        };
        i += 1;
        let oh = take(b, &mut i, 2)?;
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        let om = take(b, &mut i, 2)?;
        let mut os = 0i64;
        if b.get(i) == Some(&b':') {
            i += 1;
            os = take(b, &mut i, 2)?;
        }
        if oh > 23 || om > 59 || os > 59 {
            return None;
        }
        offset = sign * (oh * 3600 + om * 60 + os);
    }
    if i != b.len() {
        return None;
    }
    if !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    // 日の妥当性（存在しない日は fromisoformat が弾く）
    if civil_from_days(days) != (year, month, day) {
        return None;
    }
    let secs = days * 86400 + hour * 3600 + minute * 60 + second - offset;
    Some(secs * MICROS_PER_SEC + micros)
}

// ---------------------------------------------------------------------------
// 集計（average_hourly_profile）
// ---------------------------------------------------------------------------

/// 分析窓 [開始日, 終了日]（どちらも JST の暦日、終了日は昨日）。
pub fn analysis_window(now_micros: i64) -> (Date, Date) {
    let (today_days, _) = jst_day_and_hour(now_micros);
    let end = today_days - 1;
    let start = end - (ANALYSIS_WINDOW_DAYS - 1);
    (Date::from_days(start), Date::from_days(end))
}

/// 時間帯別プロファイル。
#[derive(Debug, Clone, PartialEq)]
pub struct HourlyProfile {
    /// 24要素（時 0–23 の1日あたり平均検知回数）。
    pub averages: [f64; 24],
    /// 分母（検知のあった暦日数）。
    pub days: usize,
    /// 窓内の総検知回数。
    pub total: u64,
    /// 平均が最大の時（同点は早い方）。
    pub peak_hour: usize,
    pub window_start: Date,
    pub window_end: Date,
}

/// 検知ログから時間帯別の1日平均プロファイルを計算する純関数。
/// 窓の外と未来の記録は無視する。検知のあった日が ANALYSIS_MIN_DAYS
/// 未満なら None。
pub fn average_hourly_profile(
    records: &[ActivityRecord],
    now_micros: i64,
) -> Option<HourlyProfile> {
    let (start, end) = analysis_window(now_micros);
    let (start_days, end_days) = (start.to_days(), end.to_days());
    let mut daily: std::collections::HashMap<i64, [u64; 24]> = std::collections::HashMap::new();
    let mut total: u64 = 0;
    for record in records {
        let Some(dt) = record_timestamp_micros(record) else {
            continue;
        };
        if dt > now_micros {
            continue;
        }
        let (day, hour) = jst_day_and_hour(dt);
        if day < start_days || day > end_days {
            continue;
        }
        daily.entry(day).or_insert([0; 24])[hour as usize] += 1;
        total += 1;
    }
    let days = daily.len();
    if days < ANALYSIS_MIN_DAYS {
        return None;
    }
    let mut averages = [0.0f64; 24];
    for hour in 0..24 {
        let sum: u64 = daily.values().map(|counts| counts[hour]).sum();
        averages[hour] = sum as f64 / days as f64;
    }
    let mut peak_hour = 0usize;
    for hour in 1..24 {
        if averages[hour] > averages[peak_hour] {
            peak_hour = hour;
        }
    }
    Some(HourlyProfile {
        averages,
        days,
        total,
        peak_hour,
        window_start: start,
        window_end: end,
    })
}

// ---------------------------------------------------------------------------
// 描画レイアウト（render_hourly_chart の計算部）
// ---------------------------------------------------------------------------

/// 棒1本のレイアウト。
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBar {
    pub hour: usize,
    pub x0: f64,
    pub x1: f64,
    /// 棒の高さ（ピクセル）。平均 0 のときは描かない（0.0）。
    pub height: f64,
    pub is_peak: bool,
    /// 棒の上に置く値ラベル（平均 0 のときは None = 描かない）。
    pub value_label: Option<String>,
}

/// チャート全体のレイアウト。
#[derive(Debug, Clone, PartialEq)]
pub struct ChartLayout {
    pub width: u32,
    pub height: u32,
    /// Y 軸の最大値（最大平均に 15% のヘッドルーム、最低 0.5）。
    pub y_max: f64,
    /// 棒の基準線の Y 座標。
    pub base_y: f64,
    /// サブタイトル文。
    pub subtitle: String,
    pub bars: Vec<ChartBar>,
}

/// render_hourly_chart と同じ寸法・余白でレイアウトを計算する。
pub fn chart_layout(profile: &HourlyProfile) -> ChartLayout {
    let width = CHART_WIDTH as f64;
    let (margin_left, margin_right) = (64.0f64, 20.0f64);
    let (margin_top, margin_bottom) = (112.0f64, 52.0f64);
    let plot_w = width - margin_left - margin_right;
    let plot_h = CHART_HEIGHT as f64 - margin_top - margin_bottom;
    let base_y = margin_top + plot_h;
    let max_avg = profile.averages.iter().copied().fold(0.0f64, f64::max);
    let y_max = (max_avg * 1.15).max(0.5);
    let slot = plot_w / 24.0;
    let bar_w = slot * 0.68;
    let bars = (0..24)
        .map(|hour| {
            let avg = profile.averages[hour];
            let x0 = margin_left + slot * hour as f64 + (slot - bar_w) / 2.0;
            ChartBar {
                hour,
                x0,
                x1: x0 + bar_w,
                height: if avg > 0.0 {
                    plot_h * (avg / y_max)
                } else {
                    0.0
                },
                is_peak: hour == profile.peak_hour,
                value_label: if avg > 0.0 {
                    Some(format!("{avg:.1}"))
                } else {
                    None
                },
            }
        })
        .collect();
    ChartLayout {
        width: CHART_WIDTH,
        height: CHART_HEIGHT,
        y_max,
        base_y,
        subtitle: format!(
            "{} 〜 {}（検知のあった {} 日の平均）",
            profile.window_start.iso(),
            profile.window_end.iso(),
            profile.days
        ),
        bars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JST の日時を UTC エポックマイクロ秒にする。
    fn jst_micros(y: i64, mo: u32, d: u32, h: u32) -> i64 {
        let days = days_from_civil(y, mo, d);
        (days * 86400 + h as i64 * 3600 - JST_OFFSET_SECONDS) * MICROS_PER_SEC
    }

    fn iso_rec(y: i64, mo: u32, d: u32, h: u32) -> ActivityRecord {
        // JST 時刻の ISO 文字列（+09:00 つき）
        ActivityRecord {
            detected_at: Some(DetectedAt::IsoText(format!(
                "{y:04}-{mo:02}-{d:02}T{h:02}:00:00+09:00"
            ))),
        }
    }

    #[test]
    fn window_oracle() {
        // Python 実測: now=2026-01-31 12:00 UTC → 窓は 2026-01-01 〜 2026-01-30
        let now = jst_micros(2026, 1, 31, 21); // = 2026-01-31 12:00 UTC
        let (start, end) = analysis_window(now);
        assert_eq!(start.iso(), "2026-01-01");
        assert_eq!(end.iso(), "2026-01-30");
        // JST で日付が変わる境界: 2026-01-30 16:00 UTC = 2026-01-31 01:00 JST
        let now2 = jst_micros(2026, 1, 31, 1);
        let (start2, end2) = analysis_window(now2);
        assert_eq!(
            (start2.iso(), end2.iso()),
            ("2026-01-01".into(), "2026-01-30".into())
        );
    }

    #[test]
    fn profile_oracle() {
        // Python 実測の入力と出力
        let now = jst_micros(2026, 1, 31, 21);
        let records = vec![
            iso_rec(2026, 1, 10, 3),
            iso_rec(2026, 1, 10, 3),
            iso_rec(2026, 1, 10, 15),
            iso_rec(2026, 1, 11, 3),
            iso_rec(2026, 1, 12, 23),
            iso_rec(2025, 12, 20, 3), // 窓の外
            iso_rec(2026, 1, 31, 3),  // 今日（部分日）は除外
            iso_rec(2026, 2, 1, 3),   // 未来
            ActivityRecord {
                detected_at: Some(DetectedAt::IsoText("garbage".into())),
            },
            ActivityRecord { detected_at: None },
        ];
        let profile = average_hourly_profile(&records, now).unwrap();
        assert_eq!(profile.days, 3);
        assert_eq!(profile.total, 5);
        assert_eq!(profile.peak_hour, 3);
        assert_eq!(profile.averages[3], 1.0);
        assert!((profile.averages[15] - 1.0 / 3.0).abs() < 1e-12);
        assert!((profile.averages[23] - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(profile.window_start.iso(), "2026-01-01");
        assert_eq!(profile.window_end.iso(), "2026-01-30");
        // 検知日が3日未満なら None
        assert_eq!(average_hourly_profile(&records[..2], now), None);
        // 窓の境界（開始日・終了日は含む、前日は含まない）
        let boundary = vec![
            iso_rec(2026, 1, 1, 0),
            iso_rec(2026, 1, 2, 0),
            iso_rec(2026, 1, 30, 0),
            iso_rec(2025, 12, 31, 23),
        ];
        let profile = average_hourly_profile(&boundary, now).unwrap();
        assert_eq!(profile.days, 3);
        assert_eq!(profile.total, 3);
    }

    #[test]
    fn record_timestamp_parsing() {
        // Python 実測: オフセットなし・Z とも UTC として解釈
        let naive = ActivityRecord {
            detected_at: Some(DetectedAt::IsoText("2026-01-10T03:00:00".into())),
        };
        let zulu = ActivityRecord {
            detected_at: Some(DetectedAt::IsoText("2026-01-10T03:00:00Z".into())),
        };
        assert_eq!(
            record_timestamp_micros(&naive),
            record_timestamp_micros(&zulu)
        );
        assert_eq!(
            record_timestamp_micros(&naive),
            Some(jst_micros(2026, 1, 10, 12)) // 03:00 UTC = 12:00 JST
        );
        // 壊れた値・欠落は None
        assert_eq!(
            record_timestamp_micros(&ActivityRecord {
                detected_at: Some(DetectedAt::IsoText("123".into()))
            }),
            None
        );
        assert_eq!(
            record_timestamp_micros(&ActivityRecord { detected_at: None }),
            None
        );
        // EpochMicros はそのまま
        assert_eq!(
            record_timestamp_micros(&ActivityRecord {
                detected_at: Some(DetectedAt::EpochMicros(42))
            }),
            Some(42)
        );
    }

    #[test]
    fn chart_layout_values() {
        let mut averages = [0.0f64; 24];
        averages[3] = 1.0;
        averages[15] = 1.0 / 3.0;
        let profile = HourlyProfile {
            averages,
            days: 3,
            total: 5,
            peak_hour: 3,
            window_start: Date {
                year: 2026,
                month: 1,
                day: 1,
            },
            window_end: Date {
                year: 2026,
                month: 1,
                day: 30,
            },
        };
        let layout = chart_layout(&profile);
        assert_eq!(layout.width, 960);
        assert_eq!(layout.height, 520);
        assert_eq!(layout.base_y, 468.0);
        assert!((layout.y_max - 1.15).abs() < 1e-12);
        assert_eq!(
            layout.subtitle,
            "2026-01-01 〜 2026-01-30（検知のあった 3 日の平均）"
        );
        let peak = &layout.bars[3];
        assert!(peak.is_peak);
        assert!((peak.height - 356.0 / 1.15).abs() < 1e-9);
        assert_eq!(peak.value_label.as_deref(), Some("1.0"));
        let zero = &layout.bars[0];
        assert_eq!(zero.height, 0.0);
        assert_eq!(zero.value_label, None);
        // 棒の X 配置: slot=36.5, bar_w=24.82
        assert!((peak.x0 - (64.0 + 36.5 * 3.0 + (36.5 - 24.82) / 2.0)).abs() < 1e-9);
    }
}
