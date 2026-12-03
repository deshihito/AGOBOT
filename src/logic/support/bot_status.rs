//! サービスステータス（Web /status）用スナップショットの純粋ロジック。
//! 元: core/support/bot_status/snapshot.py の _as_count / build_snapshot /
//! _clean_day_entry / build_history（cog.py は配線のみ）
//!
//! 対象外: collect_snapshot / collect_cmd_hours / write_snapshot
//! （Bot 実データ・psutil・KV 保存の配線）。
//!
//! Python 版との差分:
//! - 日時は UNIX 秒で受け、ISO 文字列化は呼び出し側の責務
//!   （build_snapshot は整形済み文字列を受ける）。

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（FxTwitter 応答・設定の解釈用）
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

    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の真値判定（None/False/0/0.0/""/[]/{} は False）。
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

/// JSON テキストをパースする（失敗は None）。
pub fn parse_json(text: &str) -> Option<Json> {
    let mut parser = JsonParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(value)
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = match self.parse_value()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let value = self.parse_value()?;
                    pairs.push((key, value));
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Some(Json::Obj(pairs));
                        }
                        _ => return None,
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => self.parse_string(),
            't' => self.parse_lit("true", Json::Bool(true)),
            'f' => self.parse_lit("false", Json::Bool(false)),
            'n' => self.parse_lit("null", Json::Null),
            _ => self.parse_number(),
        }
    }

    fn parse_lit(&mut self, lit: &str, value: Json) -> Option<Json> {
        for expected in lit.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.pos += 1;
        }
        Some(value)
    }

    fn parse_string(&mut self) -> Option<Json> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.pos += 1;
            match c {
                '"' => return Some(Json::Str(out)),
                '\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let c = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(c)?);
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi)?);
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => self.pos += 1,
                '.' | 'e' | 'E' | '+' | '-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Some(Json::Int(v));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

pub const NAMESPACE: &str = "bot_status";
pub const SNAPSHOT_KEY: &str = "snapshot";
pub const HISTORY_KEY: &str = "history";
/// スナップショットは5分ごとに書かれるため、1日分は最大 288 サンプル。
pub const SAMPLES_PER_DAY: i64 = 24 * 12;
pub const HISTORY_DAYS: i64 = 30;
pub const CMD_HOURS_KEEP: usize = 48;

/// Python の int() 文字列解釈（前後空白・符号・アンダースコア区切り）。
fn py_int_str(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let (sign, digits) = match t.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() {
        return None;
    }
    // アンダースコアは数字の間に1つだけ置ける
    let mut value: i64 = 0;
    let mut prev_underscore = true; // 先頭のアンダースコアを禁止
    let mut any_digit = false;
    for ch in digits.chars() {
        match ch {
            '_' => {
                if prev_underscore {
                    return None;
                }
                prev_underscore = true;
            }
            '0'..='9' => {
                value = value
                    .checked_mul(10)?
                    .checked_add((ch as i64) - ('0' as i64))?;
                prev_underscore = false;
                any_digit = true;
            }
            _ => return None,
        }
    }
    if prev_underscore || !any_digit {
        return None;
    }
    Some(sign * value)
}

/// int(value) を max(0, ...) で丸める。変換できない値は 0。
pub fn as_count(value: Option<&Json>) -> i64 {
    let converted = match value {
        Some(Json::Bool(b)) => Some(if *b { 1 } else { 0 }),
        Some(Json::Int(v)) => Some(*v),
        Some(Json::Num(v)) => {
            if v.is_finite() {
                Some(*v as i64)
            } else {
                None
            }
        }
        Some(Json::Str(s)) => py_int_str(s),
        _ => None,
    };
    converted.unwrap_or(0).max(0)
}

/// 表示用の値だけからステータススナップショットを作る。
/// メモリ系の3項目は、渡されたときだけ含める。
/// started_at / now は ISO8601 文字列（now は呼び出し側で用意する）。
#[allow(clippy::too_many_arguments)]
pub fn build_snapshot(
    guild_count: Option<&Json>,
    member_count: Option<&Json>,
    latency_ms: Option<&Json>,
    started_at: Option<&str>,
    now: &str,
    process_rss_mb: Option<&Json>,
    cached_member_count: Option<&Json>,
    cached_user_count: Option<&Json>,
) -> Json {
    let mut obj: Vec<(String, Json)> = vec![
        ("updated_at".into(), Json::Str(now.to_string())),
        (
            "started_at".into(),
            started_at
                .map(|s| Json::Str(s.to_string()))
                .unwrap_or(Json::Null),
        ),
        ("guild_count".into(), Json::Int(as_count(guild_count))),
        ("member_count".into(), Json::Int(as_count(member_count))),
        (
            "latency_ms".into(),
            match latency_ms {
                Some(v) => Json::Int(as_count(Some(v))),
                None => Json::Null,
            },
        ),
    ];
    if let Some(v) = process_rss_mb {
        obj.push(("process_rss_mb".into(), Json::Int(as_count(Some(v)))));
    }
    if let Some(v) = cached_member_count {
        obj.push(("cached_member_count".into(), Json::Int(as_count(Some(v)))));
    }
    if let Some(v) = cached_user_count {
        obj.push(("cached_user_count".into(), Json::Int(as_count(Some(v)))));
    }
    Json::Obj(obj)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DayEntry {
    pub samples: i64,
    pub guilds: i64,
    pub users: i64,
}

impl DayEntry {
    fn to_json(self) -> Json {
        Json::Obj(vec![
            ("samples".into(), Json::Int(self.samples)),
            ("guilds".into(), Json::Int(self.guilds)),
            ("users".into(), Json::Int(self.users)),
        ])
    }
}

pub fn clean_day_entry(value: Option<&Json>) -> DayEntry {
    match value {
        Some(Json::Obj(_)) => DayEntry {
            samples: as_count(value.and_then(|v| v.get("samples"))),
            guilds: as_count(value.and_then(|v| v.get("guilds"))),
            users: as_count(value.and_then(|v| v.get("users"))),
        },
        _ => DayEntry::default(),
    }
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

fn iso_date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 履歴ドキュメントを1サンプル分進める。
/// days は JST の日付キー。now は UNIX 秒。
/// cmd_hours は usage_stats の時間別カウンタ（合計値）の写し。
pub fn build_history(
    previous: Option<&Json>,
    snapshot: &Json,
    cmd_hours: Option<&Json>,
    now_epoch: f64,
) -> Json {
    // JST の今日（UNIX 秒 + 9時間の日付）
    let today_days = ((now_epoch + 9.0 * 3600.0) / 86400.0).floor() as i64;
    let today_key = iso_date(today_days);
    let mut days: Vec<(String, DayEntry)> = Vec::new();
    if let Some(Json::Obj(entries)) = previous.and_then(|p| p.get("days")) {
        for (key, value) in entries {
            days.push((key.clone(), clean_day_entry(Some(value))));
        }
    }
    let pos = days.iter().position(|(k, _)| *k == today_key);
    let mut entry = match pos {
        Some(i) => days[i].1,
        None => DayEntry::default(),
    };
    entry.samples += 1;
    entry.guilds = as_count(snapshot.get("guild_count"));
    entry.users = as_count(snapshot.get("member_count"));
    match pos {
        Some(i) => days[i].1 = entry,
        None => days.push((today_key.clone(), entry)),
    }
    let cutoff = iso_date(today_days - (HISTORY_DAYS - 1));
    days.retain(|(k, _)| k.as_str() >= cutoff.as_str());
    let mut hours: Vec<(String, i64)> = Vec::new();
    if let Some(Json::Obj(entries)) = cmd_hours {
        for (key, value) in entries {
            hours.push((key.clone(), as_count(Some(value))));
        }
    }
    if hours.len() > CMD_HOURS_KEEP {
        let mut sorted: Vec<(String, i64)> = hours.clone();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        hours = sorted[sorted.len() - CMD_HOURS_KEEP..].to_vec();
    }
    Json::Obj(vec![
        (
            "days".into(),
            Json::Obj(days.into_iter().map(|(k, v)| (k, v.to_json())).collect()),
        ),
        (
            "cmd_hours".into(),
            Json::Obj(hours.into_iter().map(|(k, v)| (k, Json::Int(v))).collect()),
        ),
    ])
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を AST 抽出して実行したオラクル）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Json {
        parse_json(text).unwrap()
    }

    #[test]
    fn as_count_cases() {
        // オラクル: [5,-3,"42","x",None,3.9,True] -> [5,0,42,0,0,3,1]
        let cases: Vec<(Json, i64)> = vec![
            (Json::Int(5), 5),
            (Json::Int(-3), 0),
            (Json::Str("42".into()), 42),
            (Json::Str("x".into()), 0),
            (Json::Null, 0),
            (Json::Num(3.9), 3),
            (Json::Bool(true), 1),
        ];
        for (value, expected) in cases {
            assert_eq!(as_count(Some(&value)), expected);
        }
        assert_eq!(as_count(None), 0);
        assert_eq!(as_count(Some(&Json::Str("1_000".into()))), 1000);
        assert_eq!(as_count(Some(&Json::Num(f64::NAN))), 0);
    }

    #[test]
    fn snapshot_cases() {
        let snap = build_snapshot(
            Some(&Json::Int(12)),
            Some(&Json::Int(340)),
            None,
            Some("2026-05-01T00:00:00+00:00"),
            "2026-06-01T03:00:00+00:00",
            None,
            None,
            None,
        );
        assert_eq!(
            snap,
            j(
                r#"{"updated_at": "2026-06-01T03:00:00+00:00", "started_at": "2026-05-01T00:00:00+00:00", "guild_count": 12, "member_count": 340, "latency_ms": null}"#
            )
        );
        let snap = build_snapshot(
            Some(&Json::Str("x".into())),
            Some(&Json::Null),
            Some(&Json::Num(87.9)),
            None,
            "2026-06-01T03:00:00+00:00",
            Some(&Json::Int(512)),
            Some(&Json::Int(100)),
            None,
        );
        assert_eq!(
            snap,
            j(
                r#"{"updated_at": "2026-06-01T03:00:00+00:00", "started_at": null, "guild_count": 0, "member_count": 0, "latency_ms": 87, "process_rss_mb": 512, "cached_member_count": 100}"#
            )
        );
    }

    #[test]
    fn clean_day_cases() {
        assert_eq!(clean_day_entry(Some(&j("42"))), DayEntry::default());
        assert_eq!(
            clean_day_entry(Some(&j(r#"{"samples": 7}"#))),
            DayEntry {
                samples: 7,
                guilds: 0,
                users: 0
            }
        );
        assert_eq!(clean_day_entry(None), DayEntry::default());
    }

    #[test]
    fn history_cases() {
        // now = 2026-06-01T03:00:00Z（JST 12:00）= 1780282800
        let now = 1780282800.0;
        let snapshot = j(r#"{"guild_count": 12, "member_count": 340}"#);
        let previous = j(
            r#"{"days": {"2026-05-31": {"samples": 10, "guilds": 11, "users": 300}, "2026-06-01": {"samples": 3, "guilds": 1, "users": 2}, "2026-05-03": {"samples": 1, "guilds": 2, "users": 3}, "2026-05-02": {"samples": 9, "guilds": 9, "users": 9}, "bad-entry": "x"}}"#,
        );
        // cmd_hours 60件（ソート済みキー）→ 末尾48件
        let mut hours_obj = String::from("{");
        for i in 0..60 {
            if i > 0 {
                hours_obj.push(',');
            }
            hours_obj.push_str(&format!(
                r#""2026-05-{:02}T{:02}": {}"#,
                30 + i / 24,
                i % 24,
                i
            ));
        }
        hours_obj.push('}');
        let cmd_hours = j(&hours_obj);
        let history = build_history(Some(&previous), &snapshot, Some(&cmd_hours), now);
        let days = history.get("days").unwrap();
        // 2026-05-02 は cutoff（2026-05-03）未満で落ちる。"bad-entry" は
        // 文字列比較で残る（Python 版の動きそのまま）。
        let keys: Vec<&str> = match days {
            Json::Obj(entries) => entries.iter().map(|(k, _)| k.as_str()).collect(),
            _ => panic!(),
        };
        assert_eq!(
            keys,
            ["2026-05-31", "2026-06-01", "2026-05-03", "bad-entry"]
        );
        assert_eq!(
            days.get("2026-06-01"),
            Some(&j(r#"{"samples": 4, "guilds": 12, "users": 340}"#))
        );
        assert_eq!(
            days.get("bad-entry"),
            Some(&j(r#"{"samples": 0, "guilds": 0, "users": 0}"#))
        );
        let hours = history.get("cmd_hours").unwrap();
        if let Json::Obj(entries) = hours {
            assert_eq!(entries.len(), 48);
            assert_eq!(entries[0].0, "2026-05-30T12");
            assert_eq!(entries[47].0, "2026-05-32T11");
        } else {
            panic!();
        }
        // previous 無し
        let history = build_history(None, &snapshot, None, now);
        assert_eq!(
            history,
            j(
                r#"{"days": {"2026-06-01": {"samples": 1, "guilds": 12, "users": 340}}, "cmd_hours": {}}"#
            )
        );
    }
}
