//! 原本 web/lib/ の純粋ロジック移植モジュール群。
//!
//! 原本は Next.js の lib/（TypeScript）。環境変数・fetch・DB に触れない
//! 純粋ロジックだけをここへ寄せ、API ルートやページからはこのモジュールを
//! 経由して使う。モジュール名は原本ファイル名に対応させる
//! （site.ts → site、games-catalog.ts → games_catalog など）。

pub mod ads_core;
pub mod balku_cpu;
pub mod balku_game;
pub mod bgcut;
pub mod bgcut_core;
pub mod bgcut_token;
pub mod catalog;
pub mod dashboard_core;
pub mod games_catalog;
pub mod hoyo;
pub mod lll_battle;
pub mod lll_game;
pub mod lll_server;
pub mod one_prompter;
pub mod online;
pub mod site;
pub mod viewslopper;
pub mod viewslopper_server;
pub mod worldbox;

/// 1970-01-01 からの経過日数 → (年, 月, 日)。Howard Hinnant の civil_from_days。
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (年, 月, 日) → 1970-01-01 からの経過日数。days_from_civil。
pub(crate) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400; // [0, 399]
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d as i64 - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

pub(crate) fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub(crate) fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// ISO 8601 形式の日時文字列を Unix ミリ秒へ変換する（JS の Date.parse の
/// ISO 形式サブセット）。解釈できない場合は None（Date.parse の NaN 相当）。
/// 対応形式: `YYYY-MM-DD` / `YYYY-MM-DD[T ]HH:MM[:SS[.fff]][Z|±HH:MM|±HHMM|±HH]`
/// オフセット省略時は UTC として解釈する（Date.parse は日付のみ形式を UTC、
/// 日時形式をローカル時刻として解釈するが、Bot の書き出す ISO 文字列は
/// 常にオフセット付きのため実用上の差はない）。
pub(crate) fn parse_iso8601_ms(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let take_digits = |bytes: &[u8], pos: &mut usize, n: usize| -> Option<i64> {
        let mut value: i64 = 0;
        for _ in 0..n {
            let b = *bytes.get(*pos)?;
            if !b.is_ascii_digit() {
                return None;
            }
            value = value * 10 + (b - b'0') as i64;
            *pos += 1;
        }
        Some(value)
    };
    let year = take_digits(bytes, &mut pos, 4)?;
    if bytes.get(pos) != Some(&b'-') {
        return None;
    }
    pos += 1;
    let month = take_digits(bytes, &mut pos, 2)? as u32;
    if bytes.get(pos) != Some(&b'-') {
        return None;
    }
    pos += 1;
    let day = take_digits(bytes, &mut pos, 2)? as u32;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if pos == bytes.len() {
        return Some(days * 86_400_000);
    }
    match bytes.get(pos) {
        Some(b'T') | Some(b' ') => pos += 1,
        _ => return None,
    }
    let hour = take_digits(bytes, &mut pos, 2)?;
    if bytes.get(pos) != Some(&b':') {
        return None;
    }
    pos += 1;
    let minute = take_digits(bytes, &mut pos, 2)?;
    let mut second: i64 = 0;
    let mut millis: i64 = 0;
    if bytes.get(pos) == Some(&b':') {
        pos += 1;
        second = take_digits(bytes, &mut pos, 2)?;
        if bytes.get(pos) == Some(&b'.') {
            pos += 1;
            let start = pos;
            let mut frac: i64 = 0;
            let mut digits = 0;
            while let Some(b) = bytes.get(pos) {
                if !b.is_ascii_digit() {
                    break;
                }
                if digits < 3 {
                    frac = frac * 10 + (b - b'0') as i64;
                    digits += 1;
                }
                pos += 1;
            }
            if pos == start {
                return None;
            }
            while digits < 3 {
                frac *= 10;
                digits += 1;
            }
            millis = frac;
        }
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut offset_ms: i64 = 0;
    match bytes.get(pos) {
        None => {}
        Some(b'Z') | Some(b'z') => pos += 1,
        Some(sign @ (b'+' | b'-')) => {
            let sign = if *sign == b'-' { -1 } else { 1 };
            pos += 1;
            let oh = take_digits(bytes, &mut pos, 2)?;
            let om = if bytes.get(pos) == Some(&b':') {
                pos += 1;
                take_digits(bytes, &mut pos, 2)?
            } else if bytes.get(pos).is_some_and(|b| b.is_ascii_digit()) {
                take_digits(bytes, &mut pos, 2)?
            } else {
                0
            };
            if oh > 23 || om > 59 {
                return None;
            }
            offset_ms = sign * (oh * 3_600_000 + om * 60_000);
        }
        _ => return None,
    }
    if pos != bytes.len() {
        return None;
    }
    Some(
        days * 86_400_000 + hour * 3_600_000 + minute * 60_000 + second * 1_000 + millis
            - offset_ms,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso8601_parsing() {
        assert_eq!(parse_iso8601_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso8601_ms("1970-01-01"), Some(0));
        assert_eq!(
            parse_iso8601_ms("2026-12-01T00:00:00+09:00"),
            Some(1_796_083_200_000 - 32_400_000)
        );
        assert_eq!(
            parse_iso8601_ms("2026-12-01T12:34:56.789Z"),
            parse_iso8601_ms("2026-12-01T12:34:56.789+00:00")
        );
        assert_eq!(parse_iso8601_ms("2026-13-01"), None);
        assert_eq!(parse_iso8601_ms("2026-02-30"), None);
        assert_eq!(parse_iso8601_ms("not-a-date"), None);
        assert_eq!(parse_iso8601_ms(""), None);
    }

    #[test]
    fn civil_round_trip() {
        for (y, m, d) in [(1970, 1, 1), (2026, 12, 1), (2000, 2, 29), (1900, 3, 1)] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
    }
}
