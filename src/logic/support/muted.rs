//! ミュートの保存データ解釈と期限管理の純粋ロジック。
//! 元: core/support/muted/cog.py の parse_guild / _apply / guild_value /
//! unmute_expired の期限選定
//!
//! 対象外: ロール付け外し・メンバー取得・KV 保存（save / _unmute の
//! Discord 配線）。
//!
//! Python 版との差分:
//! - 日時は UNIX 秒＋元の UTC オフセット（秒）の組で保持し、
//!   isoformat() の再現に使う（Python は tzinfo を保持する）。
//! - mutes が dict でない保存データは Python 版では例外になるが、
//!   ここでは空として読み飛ばす。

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

pub const NAMESPACE: &str = "muted";
pub const EMBED_COLOR: u32 = 0xFFFFFF;

// ---------------------------------------------------------------------
// 日時パース/整形（fromisoformat / isoformat の代表形式）
// ---------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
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

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// fromisoformat を (UNIX 秒, オフセット秒) で返す。オフセット無しは UTC。
fn parse_iso8601_with_offset(text: &str) -> Option<(f64, i64)> {
    let text = text.replace('Z', "+00:00");
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let read_digits = |bytes: &[u8], i: &mut usize, max: usize| -> Option<(i64, usize)> {
        let mut value: i64 = 0;
        let mut count = 0usize;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() && count < max {
            value = value * 10 + (bytes[*i] - b'0') as i64;
            *i += 1;
            count += 1;
        }
        if count == 0 {
            None
        } else {
            Some((value, count))
        }
    };
    let (year, yc) = read_digits(bytes, &mut i, 4)?;
    if yc != 4 || bytes.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let (month, mc) = read_digits(bytes, &mut i, 2)?;
    if mc != 2 || bytes.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let (day, dc) = read_digits(bytes, &mut i, 2)?;
    if dc != 2 || !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    let mut hour = 0i64;
    let mut minute = 0i64;
    let mut second = 0i64;
    let mut frac = 0.0f64;
    if i < bytes.len() {
        i += 1;
        let (h, hc) = read_digits(bytes, &mut i, 2)?;
        if hc != 2 || bytes.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        let (mi, mic) = read_digits(bytes, &mut i, 2)?;
        if mic != 2 {
            return None;
        }
        hour = h;
        minute = mi;
        if bytes.get(i) == Some(&b':') {
            i += 1;
            let (s, sc) = read_digits(bytes, &mut i, 2)?;
            if sc != 2 {
                return None;
            }
            second = s;
            if bytes.get(i) == Some(&b'.') || bytes.get(i) == Some(&b',') {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let digits: String = text[start..i].to_string();
                frac = format!("0.{digits}").parse::<f64>().ok()?;
            }
        }
        if hour > 23 || minute > 59 || second > 60 {
            return None;
        }
    }
    let mut offset = 0i64;
    if i < bytes.len() {
        let sign = match bytes[i] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => return None,
        };
        i += 1;
        let rest = &text[i..];
        let (oh, om, os_) = if let Some(colon) = rest.find(':') {
            let oh: i64 = rest[..colon].parse().ok()?;
            let tail = &rest[colon + 1..];
            let (om, os_) = if let Some(c2) = tail.find(':') {
                (
                    tail[..c2].parse::<i64>().ok()?,
                    tail[c2 + 1..].parse::<i64>().ok()?,
                )
            } else {
                (tail.parse::<i64>().ok()?, 0)
            };
            (oh, om, os_)
        } else if rest.len() == 4 {
            (
                rest[..2].parse::<i64>().ok()?,
                rest[2..].parse::<i64>().ok()?,
                0,
            )
        } else if rest.len() == 2 {
            (rest.parse::<i64>().ok()?, 0, 0)
        } else {
            return None;
        };
        offset = sign * (oh * 3600 + om * 60 + os_);
    }
    let days = days_from_civil(year, month, day);
    Some((
        days as f64 * 86400.0 + (hour * 3600 + minute * 60 + second) as f64 + frac - offset as f64,
        offset,
    ))
}

/// datetime.isoformat() の再現（オフセット付き）。
fn isoformat(epoch: f64, offset: i64) -> String {
    let local = epoch + offset as f64;
    let days = (local / 86400.0).floor() as i64;
    let rem = local - days as f64 * 86400.0;
    let secs = rem.floor() as i64;
    let micros = ((rem - secs as f64) * 1_000_000.0).round() as i64;
    let (y, m, d) = civil_from_days(days);
    let (hh, mm, ss) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    let frac_text = if micros > 0 {
        format!(".{micros:06}")
    } else {
        String::new()
    };
    let sign = if offset < 0 { "-" } else { "+" };
    let abs = offset.abs();
    let off_text = if abs % 60 != 0 {
        format!(
            "{sign}{:02}:{:02}:{:02}",
            abs / 3600,
            (abs % 3600) / 60,
            abs % 60
        )
    } else {
        format!("{sign}{:02}:{:02}", abs / 3600, (abs % 3600) / 60)
    };
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}{frac_text}{off_text}")
}

// ---------------------------------------------------------------------
// 保存データの解釈
// ---------------------------------------------------------------------

/// Python の int()（失敗時は None）。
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

/// ミュート期限（UNIX 秒と元のオフセット秒）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MuteExpiry {
    pub epoch: f64,
    pub offset: i64,
}

/// 保存データ（1サーバー分）を {user_id: 期限}, 管理ロールID に戻す。
/// 壊れたエントリは読み飛ばす。
pub fn parse_guild(value: Option<&Json>) -> (Vec<(i64, MuteExpiry)>, Option<i64>) {
    let mut mutes: Vec<(i64, MuteExpiry)> = Vec::new();
    let obj = match value {
        Some(Json::Obj(_)) => value.unwrap(),
        _ => return (mutes, None),
    };
    if let Some(Json::Obj(entries)) = obj.get("mutes") {
        for (user_key, text) in entries {
            let text = match text {
                Json::Str(s) => s,
                _ => continue,
            };
            let parsed = parse_iso8601_with_offset(text);
            let user_id = user_key.trim().parse::<i64>().ok();
            if let (Some((epoch, offset)), Some(user_id)) = (parsed, user_id) {
                let expiry = MuteExpiry { epoch, offset };
                match mutes.iter_mut().find(|(uid, _)| *uid == user_id) {
                    Some(slot) => slot.1 = expiry,
                    None => mutes.push((user_id, expiry)),
                }
            }
        }
    }
    let role_raw = obj.get("admin_role_id");
    let role_id = match role_raw {
        None | Some(Json::Null) => None,
        other => py_int(other),
    };
    (mutes, role_id)
}

// ---------------------------------------------------------------------
// 状態
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MuteState {
    /// ((guild_id, user_id), 期限) — 挿入順
    pub tasks: Vec<((i64, i64), MuteExpiry)>,
    /// guild_id -> 管理ロールID
    pub admin_roles: Vec<(i64, i64)>,
}

impl MuteState {
    pub fn set_mute(&mut self, guild_id: i64, user_id: i64, expiry: MuteExpiry) {
        let key = (guild_id, user_id);
        match self.tasks.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = expiry,
            None => self.tasks.push((key, expiry)),
        }
    }

    pub fn remove_mute(&mut self, guild_id: i64, user_id: i64) {
        self.tasks.retain(|(k, _)| *k != (guild_id, user_id));
    }

    pub fn admin_role(&self, guild_id: i64) -> Option<i64> {
        self.admin_roles
            .iter()
            .find(|(gid, _)| *gid == guild_id)
            .map(|(_, role)| *role)
    }
}

/// _apply: 保存データ全体を状態へ反映する（replace なら先に空にする）。
pub fn apply_data(state: &mut MuteState, data: &Json, replace: bool) {
    if replace {
        state.tasks.clear();
        state.admin_roles.clear();
    }
    let entries = match data {
        Json::Obj(entries) => entries,
        _ => return,
    };
    for (key, value) in entries {
        let guild_id = match key.trim().parse::<i64>() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let (mutes, role_id) = parse_guild(Some(value));
        for (user_id, expiry) in mutes {
            state.set_mute(guild_id, user_id, expiry);
        }
        if let Some(role_id) = role_id {
            match state
                .admin_roles
                .iter_mut()
                .find(|(gid, _)| *gid == guild_id)
            {
                Some(slot) => slot.1 = role_id,
                None => state.admin_roles.push((guild_id, role_id)),
            }
        }
    }
}

/// guild_value: 1サーバー分の保存形式（(guild, user) のソート順、
/// 空ならキー自体を省く）。
pub fn guild_value(state: &MuteState, guild_id: i64) -> Json {
    let mut mutes: Vec<((i64, i64), MuteExpiry)> = state
        .tasks
        .iter()
        .filter(|((gid, _), _)| *gid == guild_id)
        .cloned()
        .collect();
    mutes.sort_by_key(|(key, _)| *key);
    let mut obj: Vec<(String, Json)> = Vec::new();
    if !mutes.is_empty() {
        obj.push((
            "mutes".into(),
            Json::Obj(
                mutes
                    .iter()
                    .map(|((_, uid), expiry)| {
                        (
                            uid.to_string(),
                            Json::Str(isoformat(expiry.epoch, expiry.offset)),
                        )
                    })
                    .collect(),
            ),
        ));
    }
    if let Some(role_id) = state.admin_role(guild_id) {
        obj.push(("admin_role_id".into(), Json::Int(role_id)));
    }
    Json::Obj(obj)
}

/// 期限切れ（now >= 期限）の (guild_id, user_id) を挿入順に返す。
/// 実際の解除処理は配線側。
pub fn expired_tasks(state: &MuteState, now_epoch: f64) -> Vec<(i64, i64)> {
    state
        .tasks
        .iter()
        .filter(|(_, expiry)| now_epoch >= expiry.epoch)
        .map(|(key, _)| *key)
        .collect()
}

/// is_admin_role の判定部: サーバー管理者か、管理ロール保持者か。
/// 管理ロールID が 0 のときは Python の truthiness で無効扱い。
pub fn is_admin_allowed(
    user_is_administrator: bool,
    allowed_role_id: Option<i64>,
    user_role_ids: &[i64],
) -> bool {
    if user_is_administrator {
        return true;
    }
    match allowed_role_id {
        Some(role_id) if role_id != 0 => user_role_ids.contains(&role_id),
        _ => false,
    }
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
    fn parse_guild_cases() {
        let (mutes, role) = parse_guild(Some(&j(
            r#"{"mutes": {"111": "2026-07-01T00:00:00+00:00", "222": "2026-07-02T12:00:00+00:00", "333": "broken", "444": 42}, "admin_role_id": "555"}"#,
        )));
        assert_eq!(mutes.len(), 2);
        assert_eq!(mutes[0].0, 111);
        assert_eq!(mutes[0].1.epoch, 1782864000.0);
        assert_eq!(mutes[1].0, 222);
        assert_eq!(role, Some(555));
        // 非 dict は空
        let (mutes, role) = parse_guild(Some(&j("[1]")));
        assert!(mutes.is_empty());
        assert_eq!(role, None);
        // 壊れたロールIDは None、数値はそのまま
        let (_, role) = parse_guild(Some(&j(r#"{"mutes": {}, "admin_role_id": "bad"}"#)));
        assert_eq!(role, None);
        let (_, role) = parse_guild(Some(&j(r#"{"mutes": {}, "admin_role_id": 777}"#)));
        assert_eq!(role, Some(777));
        // オフセット無しは UTC として解釈
        let (mutes, _) = parse_guild(Some(&j(r#"{"mutes": {"1": "2026-07-01T00:00:00"}}"#)));
        assert_eq!(mutes[0].1.epoch, 1782864000.0);
        assert_eq!(mutes[0].1.offset, 0);
    }

    #[test]
    fn guild_value_cases() {
        let mut state = MuteState::default();
        let e1 = MuteExpiry {
            epoch: 1782950400.0,
            offset: 0,
        }; // 2026-07-02
        let e2 = MuteExpiry {
            epoch: 1782864000.0,
            offset: 0,
        }; // 2026-07-01
        let e3 = MuteExpiry {
            epoch: 1783036800.0,
            offset: 0,
        }; // 2026-07-03
        state.set_mute(1, 20, e2);
        state.set_mute(1, 10, e1);
        state.set_mute(2, 30, e3);
        state.admin_roles.push((1, 999));
        assert_eq!(
            guild_value(&state, 1),
            j(
                r#"{"mutes": {"10": "2026-07-02T00:00:00+00:00", "20": "2026-07-01T00:00:00+00:00"}, "admin_role_id": 999}"#
            )
        );
        assert_eq!(
            guild_value(&state, 2),
            j(r#"{"mutes": {"30": "2026-07-03T00:00:00+00:00"}}"#)
        );
        assert_eq!(guild_value(&state, 3), j("{}"));
    }

    #[test]
    fn apply_and_expired_cases() {
        let mut state = MuteState::default();
        apply_data(
            &mut state,
            &j(
                r#"{"100": {"mutes": {"7": "2026-07-01T00:00:00+00:00"}, "admin_role_id": 5}, "bad": {"mutes": {}}}"#,
            ),
            true,
        );
        assert_eq!(state.tasks.len(), 1);
        assert_eq!(state.admin_role(100), Some(5));
        // 期限ちょうどで対象（now >= expire）
        assert_eq!(expired_tasks(&state, 1782864000.0), [(100, 7)]);
        assert!(expired_tasks(&state, 1782863999.0).is_empty());
        state.remove_mute(100, 7);
        assert!(state.tasks.is_empty());
        assert!(is_admin_allowed(true, None, &[]));
        assert!(is_admin_allowed(false, Some(5), &[1, 5]));
        assert!(!is_admin_allowed(false, Some(5), &[1]));
        assert!(!is_admin_allowed(false, Some(0), &[0]));
        assert!(!is_admin_allowed(false, None, &[5]));
    }
}
