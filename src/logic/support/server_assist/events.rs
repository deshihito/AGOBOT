//! イベントの純粋ロジック。
//! 元: core/support/server_assist/features/events.py
//!
//! 設定の正規化、自由文からの開始時刻パース（JST）、RSVP の集計、
//! Embed 用の表示データの組み立てを移植する。KVStore への実保存、
//! Discord の Scheduled Event 連携、RSVP の実受付は対象外。
//!
//! Python 版との差分:
//! - 日時は Unix 秒（UTC）で受け渡し、JST への変換は内部で行う。
//! - 日時パターンの正規表現は依存追加を避けるため手続き的に再現する。
//!   `\d` は ASCII 数字と全角数字を受ける。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "events";
pub const LABEL: &str = "イベント";
pub const DESCRIPTION: &str = "日時と場所を添えて、参加・不参加・未定を受け付けます。";
pub const ORDER: u32 = 120;

pub const CREATE_COOLDOWN: f64 = 60.0;
pub const RSVP_COOLDOWN: f64 = 2.0;
pub const REFRESH_COOLDOWN: f64 = 2.0;
pub const CHOICES: [&str; 3] = ["yes", "no", "maybe"];
/// Scheduled Event の既定の長さ（秒）。
pub const SCHEDULED_DEFAULT_DURATION_SECONDS: i64 = 2 * 3600;

const JST_OFFSET_SECONDS: i64 = 9 * 3600;

/// イベントの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventsSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub sync_scheduled: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> EventsSettings {
    EventsSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
        sync_scheduled: setting_bool(raw, "sync_scheduled"),
    }
}

// ---------------------------------------------------------------------
// 暦計算（datetime の再現）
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

/// Python の datetime コンストラクタが受け付ける範囲か。
fn valid_datetime(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> bool {
    (1..=9999).contains(&year)
        && (1..=12).contains(&month)
        && day >= 1
        && day <= days_in_month(year, month)
        && (0..=23).contains(&hour)
        && (0..=59).contains(&minute)
}

/// 民用日から epoch 日数へ（Howard Hinnant の days_from_civil）。
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// epoch 日数から民用日へ（civil_from_days）。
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

/// JST の日時を Unix 秒（UTC）に変換する。
fn jst_to_epoch(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 - JST_OFFSET_SECONDS
}

/// Unix 秒（UTC）から JST の (年, 月, 日) を得る。
fn jst_date(epoch: i64) -> (i64, i64, i64) {
    let jst = epoch + JST_OFFSET_SECONDS;
    civil_from_days(jst.div_euclid(86400))
}

// ---------------------------------------------------------------------
// 日時パターン（正規表現の手続き的再現）
// ---------------------------------------------------------------------

fn digit_value(ch: char) -> Option<i64> {
    match ch {
        '0'..='9' => Some(ch as i64 - '0' as i64),
        '０'..='９' => Some(ch as i64 - '０' as i64),
        _ => None,
    }
}

enum Token {
    /// \d{min,max}（キャプチャ）
    Digits(usize, usize),
    /// 1文字の候補集合
    OneOf(&'static [char]),
    /// \s*（空白の連続、キャプチャなし）
    Spaces,
}

/// 左端のマッチを探す正規表現エンジンの最小再現（貪欲＋バックトラック）。
fn search_pattern(chars: &[char], tokens: &[Token]) -> Option<Vec<i64>> {
    for start in 0..=chars.len() {
        let mut captures = Vec::new();
        if match_tokens(chars, start, tokens, 0, &mut captures) {
            return Some(captures);
        }
    }
    None
}

fn match_tokens(
    chars: &[char],
    pos: usize,
    tokens: &[Token],
    index: usize,
    captures: &mut Vec<i64>,
) -> bool {
    if index == tokens.len() {
        return true;
    }
    match &tokens[index] {
        Token::Digits(min, max) => {
            let mut len = *max;
            loop {
                if len >= *min && pos + len <= chars.len() {
                    let mut value: i64 = 0;
                    let mut ok = true;
                    for ch in &chars[pos..pos + len] {
                        match digit_value(*ch) {
                            Some(d) => value = value * 10 + d,
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        captures.push(value);
                        if match_tokens(chars, pos + len, tokens, index + 1, captures) {
                            return true;
                        }
                        captures.pop();
                    }
                }
                if len == *min {
                    return false;
                }
                len -= 1;
            }
        }
        Token::OneOf(candidates) => {
            if pos < chars.len() && candidates.contains(&chars[pos]) {
                match_tokens(chars, pos + 1, tokens, index + 1, captures)
            } else {
                false
            }
        }
        Token::Spaces => {
            let mut end = pos;
            while end < chars.len() && chars[end].is_whitespace() {
                end += 1;
            }
            // 貪欲に取り、必要なら戻す
            loop {
                if match_tokens(chars, end, tokens, index + 1, captures) {
                    return true;
                }
                if end == pos {
                    return false;
                }
                end -= 1;
            }
        }
    }
}

/// `parse_start_time`: 自由文の日時から開始時刻（JST）を読む。
/// 対応形式: 2026/10/30 20:00 / 10/30 20:00 / 10月30日 20:00。
/// 年なしは今年、過ぎていれば来年として解釈する。読めない・過去なら None。
/// `now` は Unix 秒（UTC）。
pub fn parse_start_time(text: &str, now: i64) -> Option<i64> {
    let chars: Vec<char> = text.chars().collect();
    let full = [
        Token::Digits(4, 4),
        Token::OneOf(&['/', '-']),
        Token::Digits(1, 2),
        Token::OneOf(&['/', '-']),
        Token::Digits(1, 2),
        Token::OneOf(&[' ', 'T']),
        Token::Digits(1, 2),
        Token::OneOf(&[':']),
        Token::Digits(2, 2),
    ];
    if let Some(groups) = search_pattern(&chars, &full) {
        let (year, month, day, hour, minute) =
            (groups[0], groups[1], groups[2], groups[3], groups[4]);
        if !valid_datetime(year, month, day, hour, minute) {
            return None;
        }
        let start = jst_to_epoch(year, month, day, hour, minute);
        return if start > now { Some(start) } else { None };
    }
    let short = [
        Token::Digits(1, 2),
        Token::OneOf(&['/']),
        Token::Digits(1, 2),
        Token::OneOf(&[' ', 'T']),
        Token::Digits(1, 2),
        Token::OneOf(&[':']),
        Token::Digits(2, 2),
    ];
    let jp = [
        Token::Digits(1, 2),
        Token::OneOf(&['月']),
        Token::Digits(1, 2),
        Token::OneOf(&['日']),
        Token::Spaces,
        Token::Digits(1, 2),
        Token::OneOf(&[':']),
        Token::Digits(2, 2),
    ];
    let groups = search_pattern(&chars, &short).or_else(|| search_pattern(&chars, &jp))?;
    let (month, day, hour, minute) = (groups[0], groups[1], groups[2], groups[3]);
    let (mut year, _, _) = jst_date(now);
    if !valid_datetime(year, month, day, hour, minute) {
        return None;
    }
    if jst_to_epoch(year, month, day, hour, minute) < now - 86400 {
        year += 1;
    }
    if !valid_datetime(year, month, day, hour, minute) {
        return None;
    }
    let start = jst_to_epoch(year, month, day, hour, minute);
    if start > now {
        Some(start)
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// エントリの集計と表示
// ---------------------------------------------------------------------

/// `_users`: エントリの参加者 ID 列（整数だけを通す。bool は 1/0 になる）。
pub fn users(entry: &Json, field: &str) -> Vec<i64> {
    match entry.get(field) {
        Some(Json::Arr(items)) => items.iter().filter_map(|v| v.as_int_loose()).collect(),
        _ => Vec::new(),
    }
}

/// `_status_label`: 終了か受付中か。
pub fn status_label(entry: &Json) -> &'static str {
    if entry.get("status").and_then(|v| v.as_str()) == Some("closed") {
        "終了"
    } else {
        "受付中"
    }
}

fn entry_text(entry: &Json, key: &str, fallback: &str) -> String {
    match entry.get(key) {
        Some(v) if v.truthy() => py_str(v),
        _ => fallback.to_string(),
    }
}

/// イベント Embed の表示データ（`build_embed`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEmbed {
    pub title: String,
    pub description: String,
    pub fields: Vec<(String, String, bool)>,
    pub footer: String,
}

/// `build_embed`: イベントエントリから表示データを組み立てる。
pub fn event_embed(entry: &Json) -> EventEmbed {
    let when_text = entry_text(entry, "when_text", "未設定");
    let location = entry_text(entry, "location", "未設定");
    let description = format!(
        "{}\n\n**日時**: {}\n**場所**: {}",
        truncate_chars(&entry_text(entry, "description", ""), 3500),
        truncate_chars(&when_text, 200),
        truncate_chars(&location, 200)
    );
    let mut fields = vec![
        (
            "参加".to_string(),
            users(entry, "yes").len().to_string(),
            true,
        ),
        (
            "不参加".to_string(),
            users(entry, "no").len().to_string(),
            true,
        ),
        (
            "未定".to_string(),
            users(entry, "maybe").len().to_string(),
            true,
        ),
        ("状態".to_string(), status_label(entry).to_string(), true),
    ];
    if entry.get("scheduled_event_id").map(|v| v.truthy()) == Some(true) {
        fields.push(("Discordイベント".to_string(), "連携済み".to_string(), true));
    }
    EventEmbed {
        title: truncate_chars(&entry_text(entry, "title", "イベント"), 256),
        description: truncate_chars(&description, 4096),
        fields,
        footer: truncate_chars(
            &format!("作成: {}", entry_text(entry, "author_name", "メンバー")),
            2048,
        ),
    }
}

/// パネル Embed の表示データ（`build_panel_embed`）。
pub fn panel_embed() -> (String, String) {
    (
        "イベント".to_string(),
        "投稿されたイベントには「参加 / 不参加 / 未定」で回答できます。\n終了できるのは作成者か「サーバーの管理」権限を持つ人だけです。"
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    // 2026-10-01 12:00 JST = 2026-10-01 03:00 UTC
    const NOW: i64 = 1790823600;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(12)),
            ("sync_scheduled", Json::Bool(true)),
        ]));
        assert_eq!(
            s,
            EventsSettings {
                enabled: true,
                channel_id: Some(12),
                sync_scheduled: true,
            }
        );
        // events の channel_id は as_int（bool を除く）
        let s = settings(&obj(vec![("channel_id", Json::Bool(true))]));
        assert_eq!(s.channel_id, None);
    }

    #[test]
    fn parse_start_time_matches_oracle() {
        let cases: [(&str, Option<i64>); 19] = [
            ("2026/10/30 20:00", Some(1793358000)),
            ("2026-10-30T20:00", Some(1793358000)),
            ("10/30 20:00", Some(1793358000)),
            ("10月30日 20:00", Some(1793358000)),
            ("10月30日20:00", Some(1793358000)),
            ("9/30 20:00", None),
            ("10/1 11:59", None),
            ("10/1 12:00", None),
            ("10/1 12:01", Some(1790823660)),
            ("明日 20:00", None),
            ("", None),
            ("2026/13/40 25:00", None),
            ("2/29 10:00", None),
            ("12/31 23:59", Some(1798729140)),
            ("1/1 0:00", Some(1798729200)),
            ("2025/12/31 23:59", None),
            ("prefix 10/30 20:00 suffix", Some(1793358000)),
            ("2026/2/29 10:00", None),
            ("2028/2/29 10:00", Some(1835398800)),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_start_time(input, NOW), expected, "input: {}", input);
        }
    }

    #[test]
    fn users_matches_oracle() {
        let entry = obj(vec![(
            "yes",
            Json::Arr(vec![
                Json::Int(1),
                Json::Bool(true),
                Json::Num(2.5),
                Json::Str("3".into()),
                Json::Int(4),
            ]),
        )]);
        assert_eq!(users(&entry, "yes"), vec![1, 1, 4]);
        assert_eq!(users(&obj(vec![]), "yes"), Vec::<i64>::new());
        let entry = obj(vec![("yes", Json::Int(5))]);
        assert_eq!(users(&entry, "yes"), Vec::<i64>::new());
    }

    #[test]
    fn status_label_matches_oracle() {
        assert_eq!(
            status_label(&obj(vec![("status", Json::Str("closed".into()))])),
            "終了"
        );
        assert_eq!(
            status_label(&obj(vec![("status", Json::Str("open".into()))])),
            "受付中"
        );
        assert_eq!(status_label(&obj(vec![])), "受付中");
    }

    #[test]
    fn event_embed_matches_oracle() {
        let entry = obj(vec![
            ("title", Json::Str("オフ会".into())),
            ("description", Json::Str("説明".into())),
            ("when_text", Json::Str("10/30 20:00".into())),
            ("location", Json::Str("東京".into())),
            ("yes", Json::Arr(vec![Json::Int(1), Json::Int(2)])),
            ("no", Json::Arr(vec![Json::Int(3)])),
            ("maybe", Json::Arr(vec![])),
            ("author_name", Json::Str("主催".into())),
            ("scheduled_event_id", Json::Int(42)),
        ]);
        let e = event_embed(&entry);
        assert_eq!(e.title, "オフ会");
        assert_eq!(
            e.description,
            "説明\n\n**日時**: 10/30 20:00\n**場所**: 東京"
        );
        assert_eq!(
            e.fields,
            vec![
                ("参加".to_string(), "2".to_string(), true),
                ("不参加".to_string(), "1".to_string(), true),
                ("未定".to_string(), "0".to_string(), true),
                ("状態".to_string(), "受付中".to_string(), true),
                ("Discordイベント".to_string(), "連携済み".to_string(), true),
            ]
        );
        assert_eq!(e.footer, "作成: 主催");

        let e = event_embed(&obj(vec![]));
        assert_eq!(e.title, "イベント");
        assert_eq!(e.description, "\n\n**日時**: 未設定\n**場所**: 未設定");
        assert_eq!(e.fields.len(), 4);
        assert_eq!(e.footer, "作成: メンバー");
    }
}
