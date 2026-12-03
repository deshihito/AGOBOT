//! 経済循環（損失還流プール＋国庫／盗み／WORLD BOX 経済ブリッジ）の純粋ロジック。
//! 元: core/general/circulation/（economy_pool.py / steal.py /
//! worldbox_economy.py / cog.py）
//!
//! 置き場所:
//! - `economy_pool`: 損失還流プール＋国庫の残高状態と還流計算
//!   （economy_pool.py の JSON 経路＝メモリ上の状態遷移）
//! - `steal`: 盗みの制約定数・クールダウン状態・成否抽選（steal.py）
//! - `worldbox_economy`: WORLD BOX 経済オプの解釈・選別・日次集計など
//!   ワーカーの純粋関数部（worldbox_economy.py）
//!
//! 対象外: JSON ファイル保存とバッチフラッシュ、Postgres バックエンド
//! （economy_pool の DB 経路・RPC）、Discord 配線（cog.py のパネル描画と
//! コマンド）、wallet への実移動（worldbox_economy の _apply_* は
//! 非同期の配線として、金額計算だけ `gamble_settlement` に切り出した）。
//!
//! Python 版との差分:
//! - 時刻は datetime の代わりに Unix 秒（f64）で扱う。JST は UTC+9 固定。
//!   日付文字列（"YYYY-MM-DD"）が状態に残る箇所（last_release_date /
//!   steal の day）は Python 版どおり文字列で保持する。
//! - JSON の値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。
//!   整数リテラルは `Json::Int`、小数・指数表記は `Json::Num` になり、
//!   Python の int / float の区別（isinstance 判定）を再現できる。
//! - steal の `last` でオフセット無しの ISO 文字列は解釈不能として
//!   残り時間 0 に倒す（Python 版は aware との減算で TypeError になる箇所。
//!   cog が書く値は常時 +09:00 付きなので通常経路では到達しない）。

pub mod economy_pool;
pub mod steal;
pub mod worldbox_economy;

use std::collections::BTreeMap;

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

    /// Python の `isinstance(v, int) and not isinstance(v, bool)` 相当。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// Python の数値（int / float、bool は除く）を f64 で返す。
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Json::Int(n) => Some(*n as f64),
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// Python の `int(v)`（数値の 0 方向切り捨て）。数値でなければ None。
    pub fn as_int_trunc(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            Json::Num(n) => Some(*n as i64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// オブジェクトへの挿入（Python の dict 代入と同じく既存キーは置き換える）。
pub fn obj_set(pairs: &mut Vec<(String, Json)>, key: &str, value: Json) {
    if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        pairs.push((key.to_string(), value));
    }
}

/// BTreeMap を Json オブジェクトにする（キー順はソート順になる。
/// Python の dict は挿入順だが、値の意味は変わらない）。
pub fn map_to_json(map: &BTreeMap<String, i64>) -> Json {
    Json::Obj(
        map.iter()
            .map(|(k, v)| (k.clone(), Json::Int(*v)))
            .collect(),
    )
}

// ---------------------------------------------------------------------
// 最小限の JSON パーサ（json.loads の再現に必要な範囲）
// ---------------------------------------------------------------------

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

/// JSON 文字列をパースする。失敗したら None（Python の json.loads の例外相当）。
pub fn parse_json_str(text: &str) -> Option<Json> {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return None;
    }
    Some(value)
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' => self.parse_literal("true", Json::Bool(true)),
            b'f' => self.parse_literal("false", Json::Bool(false)),
            b'n' => self.parse_literal("null", Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }

    fn parse_literal(&mut self, word: &str, value: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Some(value)
        } else {
            None
        }
    }

    fn parse_object(&mut self) -> Option<Json> {
        self.pos += 1; // '{'
        let mut pairs: Vec<(String, Json)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Json::Obj(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return None;
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let value = self.parse_value()?;
            obj_set(&mut pairs, &key, value);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&mut self) -> Option<Json> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Json::Arr(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        loop {
            let byte = self.peek()?;
            self.pos += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                // サロゲートペア
                                if self.peek() == Some(b'\\') {
                                    self.pos += 1;
                                    if self.peek() == Some(b'u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let c = 0x10000
                                            + (((hi - 0xD800) as u32) << 10)
                                            + (lo as u32 - 0xDC00);
                                        out.push(char::from_u32(c)?);
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi as u32)?);
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // マルチバイト文字は UTF-8 のまま取り込む
                    let start = self.pos - 1;
                    let mut end = self.pos;
                    while end < self.bytes.len() && (self.bytes[end] & 0xC0) == 0x80 {
                        end += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.bytes[start..end]).ok()?);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let value = u16::from_str_radix(text, 16).ok()?;
        self.pos += 4;
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' => self.pos += 1,
                b'.' | b'e' | b'E' | b'+' | b'-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if !is_float {
            if let Ok(n) = text.parse::<i64>() {
                return Some(Json::Int(n));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

// ---------------------------------------------------------------------
// 暦変換（Howard Hinnant の civil アルゴリズム）
// ---------------------------------------------------------------------

/// (年, 月, 日) → 1970-01-01 からの日数。
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 1970-01-01 からの日数 → (年, 月, 日)。
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// "YYYY-MM-DD" を日数にする。形式・範囲が壊れていれば None
/// （Python の date.fromisoformat の ValueError 相当）。
pub fn parse_iso_date_days(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let y: i64 = text.get(0..4)?.parse().ok()?;
    let m: u32 = text.get(5..7)?.parse().ok()?;
    let d: u32 = text.get(8..10)?.parse().ok()?;
    if m == 0 || m > 12 || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// 日数を "YYYY-MM-DD" にする（date.isoformat 相当）。
pub fn iso_date_string(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// JST は UTC+9 固定（夏時間なし）。
pub const JST_OFFSET_SECONDS: f64 = 9.0 * 3600.0;

/// Unix 秒 → JST の日付（日数）。
pub fn jst_day(epoch_seconds: f64) -> i64 {
    ((epoch_seconds + JST_OFFSET_SECONDS) / 86400.0).floor() as i64
}

/// Unix 秒 → JST の日付文字列。
pub fn jst_date_string(epoch_seconds: f64) -> String {
    iso_date_string(jst_day(epoch_seconds))
}

/// ISO 8601 日時文字列（オフセット付き）を Unix 秒にする。
/// オフセット無し・形式不正は None（呼び出し側で「解釈不能」として扱う）。
pub fn parse_iso_datetime_epoch(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let days = parse_iso_date_days(text.get(0..10)?)?;
    if !matches!(bytes[10], b'T' | b' ') {
        return None;
    }
    fn take2(s: &str) -> Option<(u32, &str)> {
        let (head, tail) = s.split_at(2.min(s.len()));
        let value: u32 = head.parse().ok()?;
        Some((value, tail))
    }
    let mut rest = &text[11..];
    let (hh, tail) = take2(rest)?;
    if !tail.starts_with(':') {
        return None;
    }
    let (mm, tail) = take2(&tail[1..])?;
    let mut ss: u32 = 0;
    let mut frac: f64 = 0.0;
    rest = tail;
    if let Some(tail) = rest.strip_prefix(':') {
        let (sec, tail) = take2(tail)?;
        ss = sec;
        rest = tail;
        if let Some(frac_str) = rest.strip_prefix('.') {
            let digits: String = frac_str
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.is_empty() {
                return None;
            }
            frac = format!("0.{digits}").parse().ok()?;
            rest = &frac_str[digits.len()..];
        }
    }
    if hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let offset_seconds: f64 = if rest == "Z" || rest == "z" {
        0.0
    } else if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('-') { -1.0 } else { 1.0 };
        let oh: f64 = rest.get(1..3)?.parse().ok()?;
        if !rest[3..].starts_with(':') {
            return None;
        }
        let om: f64 = rest.get(4..6)?.parse().ok()?;
        sign * (oh * 3600.0 + om * 60.0)
    } else {
        return None;
    };
    Some(
        days as f64 * 86400.0 + hh as f64 * 3600.0 + mm as f64 * 60.0 + ss as f64 + frac
            - offset_seconds,
    )
}

// ---------------------------------------------------------------------
// 残り時間の表記（cog.py の _fmt_minutes の実体は prison の format_remaining）
// ---------------------------------------------------------------------

/// 残り時間の表示（分未満は「1分未満」、時間超は小数1桁の時間）。
/// 元: core/game/hub/prison.py の format_remaining
/// （core/general/circulation/cog.py の _fmt_minutes が委譲する先）。
pub fn format_remaining(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    if seconds < 60.0 {
        return "1分未満".to_string();
    }
    let minutes = (seconds / 60.0).floor() as i64 + if seconds % 60.0 != 0.0 { 1 } else { 0 };
    if minutes >= 60 {
        format!("約{:.1}時間", minutes as f64 / 60.0)
    } else {
        format!("約{minutes}分")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_parser_basics() {
        let value = parse_json_str(r#"{"a": 1, "b": 1.5, "c": "x", "d": [true, null], "e": 1e3}"#)
            .expect("parse");
        assert_eq!(value.get("a"), Some(&Json::Int(1)));
        assert_eq!(value.get("b"), Some(&Json::Num(1.5)));
        assert_eq!(value.get("c"), Some(&Json::Str("x".to_string())));
        assert_eq!(value.get("e"), Some(&Json::Num(1000.0)));
        // 重複キーは後勝ち（Python の dict と同じ）
        let dup = parse_json_str(r#"{"a": 1, "a": 2}"#).expect("parse");
        assert_eq!(dup.get("a"), Some(&Json::Int(2)));
        assert_eq!(parse_json_str("{bad json"), None);
        assert_eq!(parse_json_str(""), None);
        assert_eq!(parse_json_str("42"), Some(Json::Int(42)));
        assert_eq!(
            parse_json_str(r#""\u30a2\u30b4""#),
            Some(Json::Str("アゴ".to_string()))
        );
    }

    #[test]
    fn civil_roundtrip() {
        for (y, m, d) in [(1970, 1, 1), (2026, 1, 5), (2024, 2, 29), (2000, 3, 1)] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            parse_iso_date_days("2026-01-05"),
            Some(days_from_civil(2026, 1, 5))
        );
        assert_eq!(parse_iso_date_days("2026-13-01"), None);
        assert_eq!(parse_iso_date_days("2026-02-30"), None);
        assert_eq!(parse_iso_date_days("not-a-date"), None);
        assert_eq!(iso_date_string(days_from_civil(2026, 1, 5)), "2026-01-05");
    }

    #[test]
    fn iso_datetime_and_jst() {
        // 2026-03-02T10:00:00+09:00
        let epoch = parse_iso_datetime_epoch("2026-03-02T10:00:00+09:00").expect("parse");
        assert_eq!(jst_date_string(epoch), "2026-03-02");
        assert_eq!(
            parse_iso_datetime_epoch("2026-03-02T01:00:00Z"),
            Some(epoch)
        );
        assert_eq!(
            parse_iso_datetime_epoch("2026-03-02T10:00:00.500+09:00"),
            Some(epoch + 0.5)
        );
        // オフセット無しは解釈不能
        assert_eq!(parse_iso_datetime_epoch("2026-03-02T10:00:00"), None);
        assert_eq!(parse_iso_datetime_epoch("garbage"), None);
    }

    #[test]
    fn format_remaining_oracle() {
        // Python 原本（prison.format_remaining）の実測値
        let cases: [(f64, &str); 16] = [
            (0.0, "1分未満"),
            (30.0, "1分未満"),
            (59.9, "1分未満"),
            (60.0, "約1分"),
            (61.0, "約2分"),
            (119.0, "約2分"),
            (120.0, "約2分"),
            (3540.0, "約59分"),
            (3599.0, "約1.0時間"),
            (3600.0, "約1.0時間"),
            (3661.0, "約1.0時間"),
            (5400.0, "約1.5時間"),
            (7140.0, "約2.0時間"),
            (86400.0, "約24.0時間"),
            (90061.0, "約25.0時間"),
            (-5.0, "1分未満"),
        ];
        for (input, expected) in cases {
            assert_eq!(format_remaining(input), expected, "input={input}");
        }
    }
}
