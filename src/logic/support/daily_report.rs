//! 日報（オプトインDM）の購読状態とレポート文の組み立て。
//! 元: core/support/daily_report/store.py の _clean_state / 購読状態遷移 /
//! due_users / mark_sent / build_report_lines（format_remaining は
//! core/game/hub/prison.py）
//!
//! 対象外: JSON ファイルへの保存（DirtyFlushMixin のフラッシュ）と
//! DM 送信ループ（cog.py 側の配線）。
//!
//! Python 版との差分:
//! - 日時は UNIX 秒で受け、JST の日付・時刻はこちらで求める。
//! - 状態はメモリ上の構造として持ち、永続化は配線側の責務。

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

/// 日報を送る時刻（JST の時）。
pub const SEND_HOUR_JST: i64 = 21;
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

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

/// JST での (年, 月, 日, 時)。
fn jst_parts(now_epoch: f64) -> (i64, i64, i64, i64) {
    let shifted = now_epoch + 9.0 * 3600.0;
    let days = (shifted / 86400.0).floor() as i64;
    let secs = (shifted - days as f64 * 86400.0) as i64;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, secs / 3600)
}

fn jst_today(now_epoch: f64) -> String {
    let (y, m, d, _) = jst_parts(now_epoch);
    format!("{y:04}-{m:02}-{d:02}")
}

// ---------------------------------------------------------------------
// 購読状態
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportUser {
    pub opt_in: bool,
    pub last_sent: Option<String>,
}

impl ReportUser {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("opt_in".into(), Json::Bool(self.opt_in)),
            (
                "last_sent".into(),
                self.last_sent.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportState {
    pub users: Vec<(String, ReportUser)>,
}

impl ReportState {
    pub fn to_json(&self) -> Json {
        Json::Obj(vec![(
            "users".into(),
            Json::Obj(
                self.users
                    .iter()
                    .map(|(uid, entry)| (uid.clone(), entry.to_json()))
                    .collect(),
            ),
        )])
    }

    fn entry_mut(&mut self, user_id: &str) -> &mut ReportUser {
        if let Some(pos) = self.users.iter().position(|(uid, _)| uid == user_id) {
            return &mut self.users[pos].1;
        }
        self.users
            .push((user_id.to_string(), ReportUser::default()));
        &mut self.users.last_mut().unwrap().1
    }
}

/// _clean_state: 保存データの整形（壊れたエントリは読み飛ばす）。
pub fn clean_state(raw: Option<&Json>) -> ReportState {
    let mut state = ReportState::default();
    let users = match raw.and_then(|r| r.get("users")) {
        Some(Json::Obj(entries)) => entries,
        _ => return state,
    };
    for (uid, entry) in users {
        let entry_obj = match entry {
            Json::Obj(_) => entry,
            _ => continue,
        };
        let last_sent = match entry_obj.get("last_sent") {
            Some(Json::Str(s)) => Some(s.clone()),
            _ => None,
        };
        state.users.push((
            uid.clone(),
            ReportUser {
                opt_in: entry_obj.get("opt_in").map(|v| v.truthy()).unwrap_or(false),
                last_sent,
            },
        ));
    }
    state
}

pub fn is_opted_in(state: &ReportState, user_id: &str) -> bool {
    state
        .users
        .iter()
        .find(|(uid, _)| uid == user_id)
        .map(|(_, entry)| entry.opt_in)
        .unwrap_or(false)
}

/// 購読状態を設定し、設定後の状態を返す。
pub fn set_opt_in(state: &mut ReportState, user_id: &str, opt_in: bool) -> bool {
    state.entry_mut(user_id).opt_in = opt_in;
    opt_in
}

/// 購読状態を反転し、反転後の状態を返す。
pub fn toggle(state: &mut ReportState, user_id: &str) -> bool {
    let next = !is_opted_in(state, user_id);
    set_opt_in(state, user_id, next)
}

/// いま送信すべきユーザー（購読中・送信時刻経過・本日未送信）。
pub fn due_users(state: &ReportState, now_epoch: f64) -> Vec<String> {
    let (_, _, _, hour) = jst_parts(now_epoch);
    if hour < SEND_HOUR_JST {
        return Vec::new();
    }
    let today = jst_today(now_epoch);
    state
        .users
        .iter()
        .filter(|(_, entry)| entry.opt_in && entry.last_sent.as_deref() != Some(today.as_str()))
        .map(|(uid, _)| uid.clone())
        .collect()
}

/// 本日分を送信済み（または送信試行済み）として記録する。
pub fn mark_sent(state: &mut ReportState, user_id: &str, now_epoch: f64) {
    let today = jst_today(now_epoch);
    state.entry_mut(user_id).last_sent = Some(today);
}

// ---------------------------------------------------------------------
// レポート文
// ---------------------------------------------------------------------

/// core/game/hub/prison.py の format_remaining。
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

fn fmt_int_commas(value: i64) -> String {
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

/// Python の f"{value:,.2f}"。
fn fmt_float_commas(value: f64) -> String {
    let raw = format!("{value:.2}");
    let (sign, rest) = match raw.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", raw.as_str()),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    match frac_part {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// Python の int(value)（失敗時は None を返す）。
fn py_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Bool(b)) => Some(if *b { 1 } else { 0 }),
        Some(Json::Int(v)) => Some(*v),
        Some(Json::Num(v)) => {
            if v.is_finite() {
                Some(*v as i64)
            } else {
                None
            }
        }
        Some(Json::Str(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Python の float(value)（失敗時は None）。
fn py_float(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(Json::Int(v)) => Some(*v as f64),
        Some(Json::Num(v)) => Some(*v),
        Some(Json::Str(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// `int(status.get(key) or 0)`。
fn int_or_zero(status: &Json, key: &str) -> i64 {
    let value = status.get(key);
    match value {
        Some(v) if v.truthy() => py_int(Some(v)).unwrap_or(0),
        _ => 0,
    }
}

/// 経済ステータスから日報の行を作る。集計できなかった項目（None）は省く。
/// now は UNIX 秒。
pub fn build_report_lines(status: &Json, now_epoch: f64) -> Vec<String> {
    let (_, month, day, _) = jst_parts(now_epoch);
    let mut lines = vec![format!("📬 **{month:02}/{day:02} の日報**")];
    lines.push(format!(
        "AGOコイン: **{} AGO**",
        fmt_int_commas(int_or_zero(status, "balance"))
    ));
    if !matches!(status.get("rate"), None | Some(Json::Null)) {
        let tokens = match status.get("tokens") {
            Some(v) if v.truthy() => py_float(Some(v)).unwrap_or(0.0),
            _ => 0.0,
        };
        let rate = py_float(status.get("rate")).unwrap_or(0.0);
        lines.push(format!(
            "アゴトークン: **{}**（レート {} AGO）",
            fmt_float_commas(tokens),
            fmt_float_commas(rate)
        ));
    }
    if !matches!(status.get("items_total"), None | Some(Json::Null)) {
        lines.push(format!(
            "アイテム: **{} 個**（{} 種／宝箱 {} 個）",
            py_int(status.get("items_total")).unwrap_or(0),
            int_or_zero(status, "items_kinds"),
            int_or_zero(status, "boxes")
        ));
    }
    if !matches!(status.get("machines"), None | Some(Json::Null))
        && status
            .get("pending_cycles")
            .map(|v| v.truthy())
            .unwrap_or(false)
    {
        lines.push(format!(
            "工房: 受け取り可能 **{} サイクル分**",
            py_int(status.get("pending_cycles")).unwrap_or(0)
        ));
    }
    if status
        .get("commissions_ready")
        .map(|v| v.truthy())
        .unwrap_or(false)
    {
        lines.push(format!(
            "委託: 受け取り可能 **{} 件**",
            py_int(status.get("commissions_ready")).unwrap_or(0)
        ));
    }
    if !matches!(status.get("lottery_pool"), None | Some(Json::Null)) {
        lines.push(format!(
            "宝くじ: プール **{} AGO**／あなたのチケット **{} 枚**",
            fmt_int_commas(py_int(status.get("lottery_pool")).unwrap_or(0)),
            int_or_zero(status, "lottery_tickets")
        ));
    }
    if status
        .get("mining_session_left")
        .map(|v| v.truthy())
        .unwrap_or(false)
    {
        lines.push("採掘: いま掘れます".to_string());
    }
    if status
        .get("prison_remaining")
        .map(|v| v.truthy())
        .unwrap_or(false)
    {
        let remaining = py_float(status.get("prison_remaining")).unwrap_or(0.0);
        lines.push(format!(
            "🚔 逮捕中です（釈放まで{}）",
            format_remaining(remaining)
        ));
    }
    lines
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

    // 2026-06-01 の JST 21:30 / 20:30（UTC 12:30 / 11:30）
    const NOW_21: f64 = 1780317000.0;
    const NOW_20: f64 = 1780313400.0;

    #[test]
    fn clean_state_cases() {
        let raw = j(
            r#"{"users": {"111": {"opt_in": true, "last_sent": "2026-05-31"}, "222": {"opt_in": 0, "last_sent": 42}, "333": "broken", "444": {"opt_in": 1}}}"#,
        );
        let state = clean_state(Some(&raw));
        assert_eq!(
            state.to_json(),
            j(
                r#"{"users": {"111": {"opt_in": true, "last_sent": "2026-05-31"}, "222": {"opt_in": false, "last_sent": null}, "444": {"opt_in": true, "last_sent": null}}}"#
            )
        );
        assert_eq!(
            clean_state(Some(&j("[1,2]"))).to_json(),
            j(r#"{"users": {}}"#)
        );
        assert_eq!(clean_state(None).to_json(), j(r#"{"users": {}}"#));
    }

    #[test]
    fn subscription_transitions() {
        let mut state = ReportState::default();
        assert!(!is_opted_in(&state, "1"));
        assert!(toggle(&mut state, "1"));
        assert!(is_opted_in(&state, "1"));
        assert!(!toggle(&mut state, "1"));
        assert!(!set_opt_in(&mut state, "2", false));
        assert!(set_opt_in(&mut state, "2", true));
        mark_sent(&mut state, "2", NOW_21);
        assert_eq!(
            state
                .users
                .iter()
                .find(|(u, _)| u == "2")
                .unwrap()
                .1
                .last_sent
                .as_deref(),
            Some("2026-06-01")
        );
    }

    #[test]
    fn due_users_cases() {
        let raw = j(
            r#"{"users": {"1": {"opt_in": true, "last_sent": "2026-05-31"}, "2": {"opt_in": true, "last_sent": "2026-06-01"}, "3": {"opt_in": false, "last_sent": null}, "4": {"opt_in": true, "last_sent": null}}}"#,
        );
        let state = clean_state(Some(&raw));
        assert_eq!(due_users(&state, NOW_21), ["1", "4"]);
        assert!(due_users(&state, NOW_20).is_empty());
    }

    #[test]
    fn report_lines_cases() {
        let status = j(
            r#"{"balance": 1234567, "tokens": 98.7, "rate": 12.35, "items_total": 42, "items_kinds": 7, "boxes": 3, "machines": [1], "pending_cycles": 5, "commissions_ready": 2, "lottery_pool": 50000, "lottery_tickets": 4, "mining_session_left": 120, "prison_remaining": 3600}"#,
        );
        // now は JST 2026-06-01（UTC 03:00）
        let lines = build_report_lines(&status, 1780282800.0);
        assert_eq!(
            lines,
            [
                "📬 **06/01 の日報**",
                "AGOコイン: **1,234,567 AGO**",
                "アゴトークン: **98.70**（レート 12.35 AGO）",
                "アイテム: **42 個**（7 種／宝箱 3 個）",
                "工房: 受け取り可能 **5 サイクル分**",
                "委託: 受け取り可能 **2 件**",
                "宝くじ: プール **50,000 AGO**／あなたのチケット **4 枚**",
                "採掘: いま掘れます",
                "🚔 逮捕中です（釈放まで約1.0時間）",
            ]
        );
        let lines = build_report_lines(&j("{}"), 1780282800.0);
        assert_eq!(lines, ["📬 **06/01 の日報**", "AGOコイン: **0 AGO**"]);
        // rate が None なら部分的にも出ない
        let lines = build_report_lines(
            &j(r#"{"balance": 0, "rate": null, "tokens": 5}"#),
            1780282800.0,
        );
        assert_eq!(lines, ["📬 **06/01 の日報**", "AGOコイン: **0 AGO**"]);
    }

    #[test]
    fn format_remaining_cases() {
        assert_eq!(format_remaining(0.0), "1分未満");
        assert_eq!(format_remaining(59.0), "1分未満");
        assert_eq!(format_remaining(60.0), "約1分");
        assert_eq!(format_remaining(61.0), "約2分");
        assert_eq!(format_remaining(3599.0), "約1.0時間");
        assert_eq!(format_remaining(3600.0), "約1.0時間");
        assert_eq!(format_remaining(5400.0), "約1.5時間");
        assert_eq!(format_remaining(-5.0), "1分未満");
    }
}
