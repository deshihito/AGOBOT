//! タイマー告知の純粋ロジック。
//! 元: core/support/server_assist/features/timed.py
//!
//! 時刻パース（絶対/相対）、スケジュールとリマインダーの正規化、
//! 送信対象の判定（キャッチアップ窓・期限・陳腐化）を移植する。
//! 実送信と定期実行ループは対象外。
//!
//! Python 版との差分:
//! - 日時は Unix 秒（UTC、f64）で受け渡す。ISO 文字列のパースは
//!   `datetime.fromisoformat` の代表的な形式（日付のみ・T/空白区切り・
//!   秒/小数・Z/±HH:MM オフセット）を再現し、オフセット無しは UTC とみなす。
//! - ID は Python 版が uuid を内部生成するため、呼び出し側が生成した
//!   ID を渡す（既存 ID が falsy のときだけ使う）。
//! - reminder の user_id は Python 版が `isinstance(int)`（bool も通る）
//!   で受けるため `as_int_loose` で再現する（True は 1 になる）。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "timed";
pub const LABEL: &str = "タイマー告知";
pub const DESCRIPTION: &str =
    "毎日決まった時刻の告知と、「10分後」などの一回限りのリマインダーを投稿します。";
pub const ORDER: u32 = 100;

pub const MAX_SCHEDULES: usize = 10;
pub const MAX_REMINDERS: usize = 25;
pub const REMINDER_MIN_SECONDS: i64 = 30;
pub const REMINDER_MAX_SECONDS: i64 = 30 * 24 * 3600;
pub const REMINDER_STALE_DAYS: f64 = 7.0;
pub const CATCHUP_MINUTES: i64 = 2;

// ---------------------------------------------------------------------
// 暦計算（events.rs と同じ方式の最小再現）
// ---------------------------------------------------------------------

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { y + 1 } else { y }, month, day)
}

fn digit_value(ch: char) -> Option<i64> {
    match ch {
        '0'..='9' => Some(ch as i64 - '0' as i64),
        '０'..='９' => Some(ch as i64 - '０' as i64),
        _ => None,
    }
}

fn parse_digits(text: &str) -> Option<i64> {
    let mut value: i64 = 0;
    let mut any = false;
    for ch in text.chars() {
        value = value.checked_mul(10)?.checked_add(digit_value(ch)?)?;
        any = true;
    }
    if any {
        Some(value)
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// 時刻パース
// ---------------------------------------------------------------------

/// `parse_time`: "H:MM" / "HH:MM"（TIME_RE の fullmatch）。
/// 時は 0〜23（1桁も可）、分は2桁で 00〜59。
pub fn parse_time(value: &str) -> Option<(i64, i64)> {
    let text = value.trim();
    let (hour_text, minute_text) = text.split_once(':')?;
    if minute_text.contains(':') {
        return None;
    }
    // 時: ([01]?\d|2[0-3])
    let hour_digits: Vec<char> = hour_text.chars().collect();
    let hour = match hour_digits.len() {
        1 => digit_value(hour_digits[0])?,
        2 => {
            let first = digit_value(hour_digits[0])?;
            let second = digit_value(hour_digits[1])?;
            match first {
                0 | 1 => first * 10 + second,
                2 if second <= 3 => 20 + second,
                _ => return None,
            }
        }
        _ => return None,
    };
    // 分: [0-5]\d
    let minute_digits: Vec<char> = minute_text.chars().collect();
    if minute_digits.len() != 2 {
        return None;
    }
    let m_first = digit_value(minute_digits[0])?;
    let m_second = digit_value(minute_digits[1])?;
    if m_first > 5 {
        return None;
    }
    Some((hour, m_first * 10 + m_second))
}

/// `parse_relative_time`: 「10分」「2時間」「1日」「30m」「45」(分) の
/// ような相対指定を秒にする。30秒〜30日の範囲外は None。
pub fn parse_relative_time(value: &str) -> Option<i64> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    // ^(\d+)\s*(単位)?$ : 先頭の数字列を取り、残りを単位として読む
    let mut split = 0;
    for (i, ch) in text.char_indices() {
        if digit_value(ch).is_some() {
            split = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if split == 0 {
        return None;
    }
    let amount = parse_digits(&text[..split])?;
    let unit = text[split..].trim();
    let factor = match unit {
        "" | "分" | "m" => 60,
        "秒" | "s" => 1,
        "時間" | "h" => 3600,
        "日" | "d" => 86400,
        _ => return None,
    };
    let seconds = amount.checked_mul(factor)?;
    if (REMINDER_MIN_SECONDS..=REMINDER_MAX_SECONDS).contains(&seconds) {
        Some(seconds)
    } else {
        None
    }
}

/// `_parse_due_at`: ISO 8601 文字列を Unix 秒（UTC）にする。
/// オフセット無しは UTC とみなす（Python 版は timezone.utc を補う）。
pub fn parse_due_at(value: &str) -> Option<f64> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    // 日付部と時刻部
    let (date_part, time_part) = if let Some(idx) = text.find(['T', ' ']) {
        (&text[..idx], Some(&text[idx + 1..]))
    } else {
        (text, None)
    };
    let date_fields: Vec<&str> = date_part.split('-').collect();
    if date_fields.len() != 3 {
        return None;
    }
    let year = parse_digits(date_fields[0])?;
    let month = parse_digits(date_fields[1])?;
    let day = parse_digits(date_fields[2])?;
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
    {
        return None;
    }
    let mut epoch = days_from_civil(year, month, day) as f64 * 86400.0;
    if let Some(time_text) = time_part {
        let (clock, offset_seconds) = split_offset(time_text)?;
        let clock_fields: Vec<&str> = clock.split(':').collect();
        if clock_fields.len() < 2 || clock_fields.len() > 3 {
            return None;
        }
        let hour = parse_digits(clock_fields[0])?;
        let minute = parse_digits(clock_fields[1])?;
        if hour > 23 || minute > 59 {
            return None;
        }
        let mut seconds = 0.0;
        if clock_fields.len() == 3 {
            let sec_field = clock_fields[2];
            let (sec_text, frac_text) = match sec_field.split_once('.') {
                Some((s, f)) => (s, Some(f)),
                None => (sec_field, None),
            };
            let sec = parse_digits(sec_text)?;
            if sec > 59 {
                return None;
            }
            seconds = sec as f64;
            if let Some(frac) = frac_text {
                if frac.is_empty() || !frac.chars().all(|c| digit_value(c).is_some()) {
                    return None;
                }
                let digits = frac.chars().take(6).collect::<String>();
                let micros: f64 = digits.parse().ok()?;
                seconds += micros / 10f64.powi(digits.len() as i32);
            }
        }
        epoch += (hour * 3600 + minute * 60) as f64 + seconds - offset_seconds;
    }
    Some(epoch)
}

/// 時刻部の末尾から UTC オフセットを分離する（戻り値は秒）。
fn split_offset(time_text: &str) -> Option<(&str, f64)> {
    if let Some(stripped) = time_text.strip_suffix(['Z', 'z']) {
        return Some((stripped, 0.0));
    }
    // ±HH:MM / ±HHMM / ±HH（時計部本体の '-' と混同しないよう後方から探す）
    let bytes = time_text.as_bytes();
    for i in (1..bytes.len()).rev() {
        if bytes[i] == b'+' || bytes[i] == b'-' {
            let offset_text = &time_text[i + 1..];
            let sign = if bytes[i] == b'-' { -1.0 } else { 1.0 };
            let cleaned: String = offset_text.chars().filter(|c| *c != ':').collect();
            if cleaned.len() == 4 || cleaned.len() == 2 {
                let total = parse_digits(&cleaned)?;
                let (oh, om) = if cleaned.len() == 4 {
                    (total / 100, total % 100)
                } else {
                    (total, 0)
                };
                if oh > 23 || om > 59 {
                    return None;
                }
                return Some((&time_text[..i], sign * (oh * 3600 + om * 60) as f64));
            }
            return None;
        }
    }
    Some((time_text, 0.0))
}

/// Unix 秒（UTC）を Python の `datetime.isoformat()`（UTC）形式にする。
pub fn format_iso_utc(epoch: f64) -> String {
    let total_micros = (epoch * 1_000_000.0).round() as i64;
    let days = total_micros.div_euclid(86_400_000_000);
    let day_micros = total_micros.rem_euclid(86_400_000_000);
    let (year, month, day) = civil_from_days(days);
    let hour = day_micros / 3_600_000_000;
    let minute = (day_micros % 3_600_000_000) / 60_000_000;
    let second = (day_micros % 60_000_000) / 1_000_000;
    let micros = day_micros % 1_000_000;
    if micros == 0 {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
            year, month, day, hour, minute, second
        )
    } else {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}+00:00",
            year, month, day, hour, minute, second, micros
        )
    }
}

// ---------------------------------------------------------------------
// 正規化
// ---------------------------------------------------------------------

fn text_of(raw: &Json, key: &str) -> String {
    match raw.get(key) {
        Some(v) if v.truthy() => py_str(v),
        _ => String::new(),
    }
}

fn id_of(raw: &Json, generated_id: &str) -> String {
    match raw.get("id") {
        Some(v) if v.truthy() => py_str(v),
        _ => generated_id.to_string(),
    }
}

/// 定期告知1件（`_normalize` の結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub id: String,
    pub time: String,
    pub message: String,
    pub last_sent: String,
}

/// `_normalize`: 定期告知を正規化する。時刻が読めない・本文が空なら None。
/// time は5文字にゼロ埋めする（`zfill(5)`）。
pub fn normalize_schedule(raw: &Json, generated_id: &str) -> Option<Schedule> {
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    let time_value = text_of(raw, "time").trim().to_string();
    parse_time(&time_value)?;
    let message = text_of(raw, "message").trim().to_string();
    if message.is_empty() {
        return None;
    }
    let time = {
        let len = time_value.chars().count();
        if len < 5 {
            format!("{}{}", "0".repeat(5 - len), time_value)
        } else {
            time_value
        }
    };
    Some(Schedule {
        id: id_of(raw, generated_id),
        time,
        message: truncate_chars(&message, 1500),
        last_sent: text_of(raw, "last_sent"),
    })
}

/// リマインダー1件（`_normalize_reminder` の結果）。
#[derive(Debug, Clone, PartialEq)]
pub struct Reminder {
    pub id: String,
    pub user_id: i64,
    pub channel_id: Option<i64>,
    pub message: String,
    /// UTC の ISO 文字列（Python 版の保存形式）。
    pub due_at: String,
    /// 比較用の Unix 秒（UTC）。
    pub due_epoch: f64,
}

/// `_normalize_reminder`: リマインダーを正規化する。
/// 本文が空・期限が読めない・user_id が整数でないなら None。
pub fn normalize_reminder(raw: &Json, generated_id: &str) -> Option<Reminder> {
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    let message = text_of(raw, "message").trim().to_string();
    let due = raw.get("due_at").and_then(|v| {
        if v.truthy() {
            parse_due_at(&py_str(v))
        } else {
            None
        }
    });
    let user_id = raw.get("user_id").and_then(|v| v.as_int_loose());
    let due = due?;
    if message.is_empty() {
        return None;
    }
    let user_id = user_id?;
    Some(Reminder {
        id: id_of(raw, generated_id),
        user_id,
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
        message: truncate_chars(&message, 500),
        due_at: format_iso_utc(due),
        due_epoch: due,
    })
}

/// タイマー告知の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq)]
pub struct TimedSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub schedules: Vec<Schedule>,
    pub reminders: Vec<Reminder>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// スケジュール/リマインダーは ID で重複を除き（最初の1件）、
/// リマインダーは期限の文字列順に並べる。
pub fn settings(raw: &Json, id_gen: &mut dyn FnMut() -> String) -> TimedSettings {
    let mut schedules: Vec<Schedule> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("schedules") {
        for item in items {
            let generated = id_gen();
            if let Some(normalized) = normalize_schedule(item, &generated) {
                if !schedules.iter().any(|s| s.id == normalized.id) {
                    schedules.push(normalized);
                }
            }
        }
    }
    schedules.truncate(MAX_SCHEDULES);
    let mut reminders: Vec<Reminder> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("reminders") {
        for item in items {
            let generated = id_gen();
            if let Some(normalized) = normalize_reminder(item, &generated) {
                if !reminders.iter().any(|r| r.id == normalized.id) {
                    reminders.push(normalized);
                }
            }
        }
    }
    reminders.sort_by(|a, b| a.due_at.cmp(&b.due_at));
    reminders.truncate(MAX_REMINDERS);
    TimedSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
        schedules,
        reminders,
    }
}

// ---------------------------------------------------------------------
// 送信対象の判定
// ---------------------------------------------------------------------

/// `due_schedules`: 送信時刻を過ぎていて（キャッチアップ窓2分以内）、
/// 今日まだ送っていないスケジュール。
/// `today` は ISO 日付文字列、`now_minutes` は 0時からの分数。
pub fn due_schedules<'a>(
    schedules: &'a [Schedule],
    today: &str,
    now_minutes: i64,
) -> Vec<&'a Schedule> {
    let mut due = Vec::new();
    for schedule in schedules {
        let parsed = parse_time(&schedule.time);
        let (hour, minute) = match parsed {
            Some(v) => v,
            None => continue,
        };
        if schedule.last_sent == today {
            continue;
        }
        let scheduled_minutes = hour * 60 + minute;
        let diff = now_minutes - scheduled_minutes;
        if (0..=CATCHUP_MINUTES).contains(&diff) {
            due.push(schedule);
        }
    }
    due
}

/// `due_reminders`: 期限が来たリマインダー。
pub fn due_reminders(reminders: &[Reminder], now: f64) -> Vec<&Reminder> {
    reminders.iter().filter(|r| r.due_epoch <= now).collect()
}

/// 7日以上過ぎたリマインダーは送らずに破棄する（`send_due_reminders`）。
pub fn is_stale_reminder(due_epoch: f64, now: f64) -> bool {
    due_epoch < now - REMINDER_STALE_DAYS * 86400.0
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn json_str(s: &str) -> Json {
        Json::Str(s.to_string())
    }

    #[test]
    fn parse_time_matches_oracle() {
        let cases: [(&str, Option<(i64, i64)>); 9] = [
            ("7:05", Some((7, 5))),
            ("07:05", Some((7, 5))),
            ("23:59", Some((23, 59))),
            ("24:00", None),
            ("7:5", None),
            (" 12:30 ", Some((12, 30))),
            ("12:60", None),
            ("", None),
            ("0:00", Some((0, 0))),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_time(input), expected, "input: {}", input);
        }
    }

    #[test]
    fn parse_relative_time_matches_oracle() {
        let cases: [(&str, Option<i64>); 14] = [
            ("10分", Some(600)),
            ("30", Some(1800)),
            ("45s", Some(45)),
            ("2時間", Some(7200)),
            ("1日", Some(86400)),
            ("90秒", Some(90)),
            ("29秒", None),
            ("31日", None),
            ("0分", None),
            ("10 m", Some(600)),
            ("3h", Some(10800)),
            ("5x", None),
            ("", None),
            ("１０分", Some(600)),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_relative_time(input), expected, "input: {}", input);
        }
    }

    #[test]
    fn normalize_schedule_matches_oracle() {
        let raw = obj(vec![
            ("id", json_str("s1")),
            ("time", json_str("7:05")),
            ("message", json_str(" おはよう ")),
            ("last_sent", json_str("2026-01-01")),
        ]);
        let s = normalize_schedule(&raw, "gen").unwrap();
        assert_eq!(s.id, "s1");
        assert_eq!(s.time, "07:05"); // zfill(5)
        assert_eq!(s.message, "おはよう");
        assert_eq!(s.last_sent, "2026-01-01");
        assert_eq!(
            normalize_schedule(
                &obj(vec![
                    ("time", json_str("25:00")),
                    ("message", json_str("x"))
                ]),
                "gen"
            ),
            None
        );
        assert_eq!(
            normalize_schedule(
                &obj(vec![
                    ("time", json_str("7:05")),
                    ("message", json_str("  "))
                ]),
                "gen"
            ),
            None
        );
        assert_eq!(normalize_schedule(&json_str("x"), "gen"), None);
        let long = normalize_schedule(
            &obj(vec![
                ("time", json_str("7:05")),
                ("message", json_str(&"x".repeat(2000))),
            ]),
            "gen",
        )
        .unwrap();
        assert_eq!(long.message.chars().count(), 1500);
    }

    #[test]
    fn parse_due_at_matches_oracle() {
        let with_offset = parse_due_at("2026-01-02T03:04:05+09:00").unwrap();
        assert_eq!(format_iso_utc(with_offset), "2026-01-01T18:04:05+00:00");
        let naive = parse_due_at("2026-01-02 03:04:05").unwrap();
        assert_eq!(format_iso_utc(naive), "2026-01-02T03:04:05+00:00");
        assert_eq!(parse_due_at("bad"), None);
        assert_eq!(parse_due_at(""), None);
    }

    #[test]
    fn normalize_reminder_matches_oracle() {
        let raw = obj(vec![
            ("id", json_str("r1")),
            ("user_id", Json::Int(7)),
            ("channel_id", Json::Int(8)),
            ("message", json_str(" 掃除 ")),
            ("due_at", json_str("2026-01-02T03:04:05+09:00")),
        ]);
        let r = normalize_reminder(&raw, "gen").unwrap();
        assert_eq!(r.id, "r1");
        assert_eq!(r.user_id, 7);
        assert_eq!(r.channel_id, Some(8));
        assert_eq!(r.message, "掃除");
        assert_eq!(r.due_at, "2026-01-01T18:04:05+00:00");
        // user_id が無ければ None、bool は 1 として通る
        let raw = obj(vec![
            ("message", json_str("x")),
            ("due_at", json_str("2026-01-02T03:04:05+09:00")),
        ]);
        assert_eq!(normalize_reminder(&raw, "gen"), None);
        let raw = obj(vec![
            ("user_id", Json::Bool(true)),
            ("message", json_str("x")),
            ("due_at", json_str("2026-01-02T03:04:05+09:00")),
        ]);
        let r = normalize_reminder(&raw, "gen").unwrap();
        assert_eq!(r.user_id, 1);
        assert_eq!(r.channel_id, None);
    }

    #[test]
    fn settings_matches_oracle() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(3)),
            (
                "schedules",
                Json::Arr(vec![
                    obj(vec![
                        ("id", json_str("a")),
                        ("time", json_str("7:05")),
                        ("message", json_str("m1")),
                    ]),
                    obj(vec![
                        ("id", json_str("a")),
                        ("time", json_str("8:00")),
                        ("message", json_str("dup")),
                    ]),
                    obj(vec![
                        ("id", json_str("b")),
                        ("time", json_str("9:00")),
                        ("message", json_str("m2")),
                    ]),
                    obj(vec![("time", json_str("bad")), ("message", json_str("x"))]),
                ]),
            ),
            (
                "reminders",
                Json::Arr(vec![
                    obj(vec![
                        ("id", json_str("r2")),
                        ("user_id", Json::Int(1)),
                        ("message", json_str("later")),
                        ("due_at", json_str("2026-06-01T00:00:00+00:00")),
                    ]),
                    obj(vec![
                        ("id", json_str("r1")),
                        ("user_id", Json::Int(1)),
                        ("message", json_str(" sooner ")),
                        ("due_at", json_str("2026-01-01T00:00:00+00:00")),
                    ]),
                    obj(vec![
                        ("id", json_str("r1")),
                        ("user_id", Json::Int(1)),
                        ("message", json_str("dup")),
                        ("due_at", json_str("2026-03-01T00:00:00+00:00")),
                    ]),
                ]),
            ),
        ]);
        let mut counter = 0;
        let mut gen = move || {
            counter += 1;
            format!("gen{}", counter)
        };
        let s = settings(&raw, &mut gen);
        assert!(s.enabled);
        assert_eq!(s.channel_id, Some(3));
        assert_eq!(s.schedules.len(), 2);
        assert_eq!(s.schedules[0].time, "07:05");
        assert_eq!(s.schedules[1].id, "b");
        // リマインダーは期限順（r1 → r2）、重複は最初の1件
        assert_eq!(s.reminders.len(), 2);
        assert_eq!(s.reminders[0].id, "r1");
        assert_eq!(s.reminders[0].message, "sooner");
        assert_eq!(s.reminders[0].due_at, "2026-01-01T00:00:00+00:00");
        assert_eq!(s.reminders[1].id, "r2");
    }

    #[test]
    fn due_matches_oracle() {
        let schedules = vec![
            Schedule {
                id: "a".into(),
                time: "07:05".into(),
                message: "m".into(),
                last_sent: String::new(),
            },
            Schedule {
                id: "b".into(),
                time: "07:04".into(),
                message: "m".into(),
                last_sent: String::new(),
            },
            Schedule {
                id: "c".into(),
                time: "07:07".into(),
                message: "m".into(),
                last_sent: String::new(),
            },
            Schedule {
                id: "d".into(),
                time: "07:05".into(),
                message: "m".into(),
                last_sent: "2026-10-01".into(),
            },
            Schedule {
                id: "e".into(),
                time: "bad".into(),
                message: "m".into(),
                last_sent: String::new(),
            },
        ];
        // 07:06 時点: a は1分前（窓内）、b は2分前（窓内）、c は未来、d は送信済み、e は不正
        let due = due_schedules(&schedules, "2026-10-01", 7 * 60 + 6);
        let ids: Vec<&str> = due.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b"]);

        let reminders = vec![
            Reminder {
                id: "r1".into(),
                user_id: 1,
                channel_id: None,
                message: "m".into(),
                due_at: "2026-10-01T07:05:00+00:00".into(),
                due_epoch: parse_due_at("2026-10-01T07:05:00+00:00").unwrap(),
            },
            Reminder {
                id: "r2".into(),
                user_id: 1,
                channel_id: None,
                message: "m".into(),
                due_at: "2026-10-01T07:07:00+00:00".into(),
                due_epoch: parse_due_at("2026-10-01T07:07:00+00:00").unwrap(),
            },
        ];
        let now = parse_due_at("2026-10-01T07:06:00+00:00").unwrap();
        let due = due_reminders(&reminders, now);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, "r1");
        assert!(is_stale_reminder(now - 8.0 * 86400.0, now));
        assert!(!is_stale_reminder(now - 6.0 * 86400.0, now));
    }
}
