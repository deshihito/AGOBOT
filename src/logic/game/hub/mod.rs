//! ゲームハブの純粋ロジック（Discord 非依存）。
//!
//! 元: core/game/hub/（elo.py / prison.py / game_records.py /
//!     party_ranking.py）
//!
//! 構成:
//! - `elo`: ボードゲーム汎用 Elo レート（期待勝率・変動量・ストア集計）
//! - `prison`: 逮捕の期間定数・状態遷移・脱獄（成功抽選は呼び出し側の RNG）
//! - `records`: ソロ/協力ゲームの個人記録ストアと表示行の整形
//! - `party_ranking`: パーティーゲーム勝利数のメモリ集計と月次シーズン、
//!   リモート（自前 API）無効化の状態遷移
//!
//! 対象外（配線・実行側の責務）:
//! - JSON ファイルへの保存・バッチフラッシュ・旧パスからの移行読み取り
//!   （各ストアの永続化。ここでは読み込み済みの値に対する clean と
//!   メモリ上の集計・遷移だけを持つ）
//! - Discord 配線（cog.py / views*.py のパネル描画とコマンド、
//!   board_image.py の画像描画、game_guides.py のガイド表示）
//! - party_ranking の自前 API 通信そのもの（RPC/ビュー読み込み。
//!   リモート無効化と再試行の状態遷移だけを `RemoteState` に切り出した）
//! - autoplay.py / game_v2.py / game_restore.py（対局の実行と復旧）
//!
//! Python 版との差分:
//! - 時刻は datetime の代わりに Unix 秒（f64）で扱う。prison の状態は
//!   Python 版どおり ISO 文字列（JST）で保持し、変換はこのモジュールの
//!   `parse_iso8601` / `iso_jst_from_epoch` で行う。
//! - オフセット無しの ISO 文字列は解釈不能として None に倒す
//!   （Python 版は aware な now との比較で TypeError になる箇所。
//!   実際に書かれる値は常時 +09:00 付きなので通常経路では到達しない）。
//! - JSON の値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。
//!   整数リテラルは `Json::Int`、小数・指数表記は `Json::Num` になり、
//!   Python の int / float の区別（isinstance 判定）を再現できる。
//! - Python の `int()` / `float()` が例外になる壊れた値（数値化できない
//!   文字列など）は、例外の代わりに既定値へ倒す（防御的差分）。

pub mod elo;
pub mod party_ranking;
pub mod prison;
pub mod records;

// ---------------------------------------------------------------------
// 最小限の JSON 値（Python の dict/list/int/float 判定の再現用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Obj(pairs) => Some(pairs),
            _ => None,
        }
    }

    /// Python の真理値判定（bool(v)）。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(pairs) => !pairs.is_empty(),
        }
    }
}

/// Python の `int(v or default)`。v が欠落・falsy なら default、
/// truthy なら int() 変換（float は 0 方向切り捨て、bool は 1）。
/// 変換できない値は Python では例外になるが、ここでは default に倒す。
pub fn py_int(v: Option<&Json>, default: i64) -> i64 {
    let v = match v {
        Some(v) if v.truthy() => v,
        _ => return default,
    };
    match v {
        Json::Int(n) => *n,
        Json::Num(n) => *n as i64,
        Json::Bool(b) => *b as i64,
        Json::Str(s) => {
            let t = s.trim();
            if let Ok(n) = t.parse::<i64>() {
                n
            } else if let Ok(f) = t.parse::<f64>() {
                f as i64
            } else {
                default
            }
        }
        _ => default,
    }
}

/// Python の `float(v or default)`。意味は `py_int` と同じ。
pub fn py_float(v: Option<&Json>, default: f64) -> f64 {
    let v = match v {
        Some(v) if v.truthy() => v,
        _ => return default,
    };
    match v {
        Json::Int(n) => *n as f64,
        Json::Num(n) => *n,
        Json::Bool(b) => *b as i64 as f64,
        Json::Str(s) => s.trim().parse::<f64>().unwrap_or(default),
        _ => default,
    }
}

/// Python の `float(v) if v else None`。
pub fn py_float_opt(v: Option<&Json>) -> Option<f64> {
    let v = v?;
    if !v.truthy() {
        return None;
    }
    match v {
        Json::Int(n) => Some(*n as f64),
        Json::Num(n) => Some(*n),
        Json::Bool(b) => Some(*b as i64 as f64),
        Json::Str(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Python の `bool(v)`（欠落は False）。
pub fn py_bool(v: Option<&Json>) -> bool {
    v.map(|v| v.truthy()).unwrap_or(false)
}

/// Python の `str(v or "")`（prison の reason 用）。
pub fn py_str_or_empty(v: Option<&Json>) -> String {
    let v = match v {
        Some(v) if v.truthy() => v,
        _ => return String::new(),
    };
    match v {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => py_float_str(*n),
        Json::Bool(_) => "True".to_string(),
        _ => String::new(),
    }
}

/// Python の str(float) の近似（整数値は "5.0" のように小数 1 桁を保つ）。
fn py_float_str(x: f64) -> String {
    if x.is_finite() && x == x.trunc() && x.abs() < 1e16 {
        format!("{:.1}", x)
    } else {
        format!("{}", x)
    }
}

// ---------------------------------------------------------------------
// 日時変換（暦計算は Howard Hinnant の days-from-civil）
// ---------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Python の datetime.fromisoformat（3.11+）相当のパース。
/// オフセット付き（Z / ±HH:MM / ±HHMM / ±HH）のみ受理し、Unix 秒を返す。
/// オフセット無し・日付のみは解釈不能として None（モジュール冒頭の差分参照）。
pub fn parse_iso8601(text: &str) -> Option<f64> {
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
    let month = take_digits(bytes, &mut pos, 2)?;
    if bytes.get(pos) != Some(&b'-') {
        return None;
    }
    pos += 1;
    let day = take_digits(bytes, &mut pos, 2)?;
    // 日付のみは naive になるので受理しない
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
    let mut frac: f64 = 0.0;
    if bytes.get(pos) == Some(&b':') {
        pos += 1;
        second = take_digits(bytes, &mut pos, 2)?;
        if bytes.get(pos) == Some(&b'.') || bytes.get(pos) == Some(&b',') {
            pos += 1;
            let mut digits = String::new();
            while let Some(b) = bytes.get(pos) {
                if b.is_ascii_digit() {
                    digits.push(*b as char);
                    pos += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                return None;
            }
            // Python はマイクロ秒へ切り捨て
            let micros: String = format!("{:0<6}", &digits[..digits.len().min(6)]);
            frac = micros.parse::<i64>().ok()? as f64 / 1_000_000.0;
        }
    }
    let offset_seconds: i64 = match bytes.get(pos) {
        Some(b'Z') | Some(b'z') => {
            pos += 1;
            0
        }
        Some(sign @ (b'+' | b'-')) => {
            let sign = if *sign == b'-' { -1 } else { 1 };
            pos += 1;
            let oh = take_digits(bytes, &mut pos, 2)?;
            let mut om: i64 = 0;
            let mut os: i64 = 0;
            if bytes.get(pos) == Some(&b':') {
                pos += 1;
                om = take_digits(bytes, &mut pos, 2)?;
                if bytes.get(pos) == Some(&b':') {
                    pos += 1;
                    os = take_digits(bytes, &mut pos, 2)?;
                }
            } else if bytes.get(pos).map(|b| b.is_ascii_digit()).unwrap_or(false) {
                om = take_digits(bytes, &mut pos, 2)?;
            }
            sign * (oh * 3600 + om * 60 + os)
        }
        _ => return None,
    };
    if pos != bytes.len() {
        return None;
    }
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(
        days as f64 * 86400.0 + hour as f64 * 3600.0 + minute as f64 * 60.0 + second as f64 + frac
            - offset_seconds as f64,
    )
}

/// Unix 秒を JST の ISO 文字列にする（Python の
/// `datetime.astimezone(JST).isoformat()` 相当。マイクロ秒は非ゼロ時のみ）。
pub fn iso_jst_from_epoch(epoch: f64) -> String {
    let total_micros = (epoch * 1_000_000.0).round() as i64 + 32400 * 1_000_000;
    let days = total_micros.div_euclid(86400 * 1_000_000);
    let rem = total_micros.rem_euclid(86400 * 1_000_000);
    let hour = rem / (3600 * 1_000_000);
    let minute = (rem % (3600 * 1_000_000)) / (60 * 1_000_000);
    let second = (rem % (60 * 1_000_000)) / 1_000_000;
    let micros = rem % 1_000_000;
    let (y, m, d) = civil_from_days(days);
    let base = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        y, m, d, hour, minute, second
    );
    if micros > 0 {
        format!("{}.{:06}+09:00", base, micros)
    } else {
        format!("{}+09:00", base)
    }
}

// ---------------------------------------------------------------------
// 数値の表示（Python の書式指定の再現）
// ---------------------------------------------------------------------

/// Python の `format(x, "g")`（有効数字 6 桁、末尾の 0 は落とす）。
pub fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }
    let sign = if x < 0.0 { "-" } else { "" };
    // 6 桁に丸めた科学記法から桁と指数を取り出す
    let sci = format!("{:.5e}", x.abs());
    let (mantissa, exp_str) = sci.split_once('e').expect("scientific notation");
    let exp: i32 = exp_str.parse().expect("exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if (-4..6).contains(&exp) {
        // 固定小数点: 小数点位置は exp + 1 桁目
        let point = exp + 1;
        let mut out = String::new();
        if point <= 0 {
            out.push_str("0.");
            for _ in 0..(-point) {
                out.push('0');
            }
            out.push_str(&digits);
        } else if (point as usize) >= digits.len() {
            out.push_str(&digits);
            for _ in 0..(point as usize - digits.len()) {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..point as usize]);
            out.push('.');
            out.push_str(&digits[point as usize..]);
        }
        let out = if out.contains('.') {
            out.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            out
        };
        format!("{}{}", sign, out)
    } else {
        // 科学記法: 仮数の末尾 0 を落とし、指数は符号つき 2 桁以上
        let mut mant = mantissa
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string();
        if mant.is_empty() {
            mant = "0".to_string();
        }
        format!(
            "{}{}e{}{:02}",
            sign,
            mant,
            if exp < 0 { "-" } else { "+" },
            exp.abs()
        )
    }
}

/// Python の `format(n, ",")`（3 桁区切り）。
pub fn fmt_thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{}", out)
    } else {
        out
    }
}

/// Python の `format(n, "+,")`（符号つき 3 桁区切り）。
pub fn fmt_signed_thousands(n: i64) -> String {
    if n < 0 {
        fmt_thousands(n)
    } else {
        format!("+{}", fmt_thousands(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_parse_jst() {
        // 2026-11-06 12:00 JST = 2026-11-06 03:00 UTC
        assert_eq!(
            parse_iso8601("2026-11-06T12:00:00+09:00"),
            Some(1793934000.0)
        );
        assert_eq!(parse_iso8601("2026-11-06T03:00:00Z"), Some(1793934000.0));
        assert_eq!(
            parse_iso8601("2026-11-06T12:00:00.5+09:00"),
            Some(1793934000.5)
        );
        assert_eq!(parse_iso8601("2026-11-06T12:00+09:00"), Some(1793934000.0));
        assert_eq!(parse_iso8601("2026-11-06"), None);
        assert_eq!(parse_iso8601("2026-11-06T12:00:00"), None);
        assert_eq!(parse_iso8601("garbage"), None);
    }

    #[test]
    fn iso_format_jst() {
        assert_eq!(
            iso_jst_from_epoch(1793934000.0),
            "2026-11-06T12:00:00+09:00"
        );
        assert_eq!(
            iso_jst_from_epoch(1793934000.5),
            "2026-11-06T12:00:00.500000+09:00"
        );
        // 往復
        let t = 1793934000.25;
        assert_eq!(parse_iso8601(&iso_jst_from_epoch(t)), Some(t));
    }

    #[test]
    fn g_format_matches_python() {
        // Python: format(x, 'g') の実測
        assert_eq!(fmt_g(0.5), "0.5");
        assert_eq!(fmt_g(1.0), "1");
        assert_eq!(fmt_g(1.5), "1.5");
        assert_eq!(fmt_g(0.25), "0.25");
        assert_eq!(fmt_g(2.0), "2");
        assert_eq!(fmt_g(100000.0), "100000");
        assert_eq!(fmt_g(1000000.0), "1e+06");
        assert_eq!(fmt_g(0.0001), "0.0001");
        assert_eq!(fmt_g(0.00001), "1e-05");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(0.0), "0");
    }

    #[test]
    fn thousands_format() {
        assert_eq!(fmt_thousands(0), "0");
        assert_eq!(fmt_thousands(800), "800");
        assert_eq!(fmt_thousands(2000000), "2,000,000");
        assert_eq!(fmt_thousands(-1234567), "-1,234,567");
        assert_eq!(fmt_signed_thousands(600), "+600");
        assert_eq!(fmt_signed_thousands(0), "+0");
        assert_eq!(fmt_signed_thousands(-1234567), "-1,234,567");
    }

    #[test]
    fn py_number_conversions() {
        // Python: int(3.9 or 0)=3 / int("2" or 0)=2 / int(True or 0)=1 / int(0.0 or 0)=0
        assert_eq!(py_int(Some(&Json::Num(3.9)), 0), 3);
        assert_eq!(py_int(Some(&Json::Str("2".into())), 0), 2);
        assert_eq!(py_int(Some(&Json::Bool(true)), 0), 1);
        assert_eq!(py_int(Some(&Json::Num(0.0)), 0), 0);
        assert_eq!(py_int(None, 7), 7);
        assert_eq!(py_float(Some(&Json::Int(0)), 1500.0), 1500.0);
        assert_eq!(py_float(Some(&Json::Num(1523.75)), 1500.0), 1523.75);
        assert_eq!(py_float_opt(Some(&Json::Int(0))), None);
        assert_eq!(py_float_opt(Some(&Json::Int(45))), Some(45.0));
    }
}
