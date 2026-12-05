//! SNS新着通知（X / YouTube / GitHub / 汎用RSS）のパース・整形・設定整形と
//! 巡回時の新着選定の純粋ロジック。
//! 元: core/support/sns.py
//!
//! 対象外: HTTP 取得（SnsFetcher）、Discord への送信と設定パネル
//! （SnsNotifyMessage / SnsNotifyPanel 等の View）、設定の保存そのもの。
//! フィード本文は文字列（UTF-8 前提）で受ける。
//!
//! Python 版との差分:
//! - 日時は UNIX 秒（i64）で扱う。sns_epoch の ISO 解釈は
//!   datetime.fromisoformat の代表形式（YYYY-MM-DD[ T]HH:MM[:SS[.ffffff]]
//!   ＋オフセット）範囲、RFC822 解釈は parsedate_to_datetime の代表形式範囲。
//! - _sns_text の HTML エンティティ復号は数値参照＋主要な名前付き参照のみ
//!   （html.unescape の全表ではない）。
//! - XML パーサは同梱の最小実装。名前空間は {URI}local 形式に展開し、
//!   ElementTree の find/findtext/iter の意味論をフィード範囲で再現する。
//! - sns_x_since_id の isdigit 判定は ASCII／全角数字のみ。
//! - plan_poll は送信対象を seen に含めずに返す。送信に成功した分だけ
//!   呼び出し側が seen へ追加する（Python 版 _sns_poll_guild と同じで、
//!   送信失敗した新着は未読のまま次回巡回で再送される）。

use std::collections::BTreeSet;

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

// ---------------------------------------------------------------------
// Python 互換の小物
// ---------------------------------------------------------------------

/// Python の str.strip() 相当（Unicode 空白＋制御文字の一部）。
fn py_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{001C}'..='\u{001F}').contains(&c))
}

fn py_trim_owned(s: &str) -> String {
    py_trim(s).to_string()
}

/// 文字数単位の切り捨て（Python の s[:n]）。
fn py_truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Python の str(value)（スカラーのみ。再現できない型は空文字）。
fn py_str(value: &Json) -> String {
    match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => py_float_str(*n),
        Json::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Json::Null => "None".to_string(),
        _ => String::new(),
    }
}

/// Python の float の str()（整数値は "3.0" のように小数点を持つ）。
fn py_float_str(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e16 {
        format!("{n:.1}")
    } else {
        format!("{n}")
    }
}

/// `str(value or default)` 相当（falsy なら default の文字列表現）。
fn py_str_or(value: Option<&Json>, default: &str) -> String {
    match value {
        Some(v) if v.truthy() => py_str(v),
        _ => default.to_string(),
    }
}

/// core/support/common.py の _support_int（bool でない int のみ通す）。
fn support_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// Python の str.isdigit() の近似（ASCII／全角数字のみ）と int() 変換。
fn py_digit_value(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for c in s.chars() {
        let d = match c {
            '0'..='9' => c as i64 - '0' as i64,
            '０'..='９' => c as i64 - '０' as i64,
            _ => return None,
        };
        value = value.checked_mul(10)?.checked_add(d)?;
    }
    Some(value)
}

// ---------------------------------------------------------------------
// 暦変換と日時パース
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

/// ISO8601（fromisoformat の代表形式）を UNIX 秒（f64）にする。
/// オフセット無しは UTC として解釈する（sns_epoch の Python 側の動き）。
fn parse_iso8601_f64(text: &str) -> Option<f64> {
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
        // 日付と時刻の区切り（任意の1文字）。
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
    let mut offset = 0i64; // 秒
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
    Some(days as f64 * 86400.0 + (hour * 3600 + minute * 60 + second) as f64 + frac - offset as f64)
}

/// RFC822 日時（parsedate_to_datetime の代表形式）を UNIX 秒にする。
fn parse_rfc822_f64(text: &str) -> Option<f64> {
    let tokens: Vec<&str> = text
        .trim()
        .split([' ', '\t', ','])
        .filter(|t| !t.is_empty())
        .collect();
    // [曜日,] 日 月 年 時:分[:秒] [ゾーン]
    let mut idx = 0usize;
    if tokens.len() > 1 && tokens[0].chars().all(|c| c.is_ascii_alphabetic()) {
        idx = 1; // 曜日を読み飛ばす
    }
    if tokens.len() < idx + 4 {
        return None;
    }
    let day: i64 = tokens[idx].parse().ok()?;
    let month = match tokens[idx + 1].to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };
    let mut year: i64 = tokens[idx + 2].parse().ok()?;
    if year < 100 {
        year += if year < 50 { 2000 } else { 1900 };
    }
    let time_parts: Vec<i64> = tokens[idx + 3]
        .split(':')
        .map(|p| p.parse::<i64>())
        .collect::<Result<_, _>>()
        .ok()?;
    if time_parts.len() < 2 || time_parts.len() > 3 {
        return None;
    }
    let (hour, minute, second) = (
        time_parts[0],
        time_parts[1],
        if time_parts.len() == 3 {
            time_parts[2]
        } else {
            0
        },
    );
    if day < 1 || day > days_in_month(year, month) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut offset = 0i64;
    if tokens.len() > idx + 4 {
        let zone = tokens[idx + 4];
        offset = match zone.to_ascii_uppercase().as_str() {
            "GMT" | "UT" | "UTC" | "Z" => 0,
            "EST" => -5 * 3600,
            "EDT" => -4 * 3600,
            "CST" => -6 * 3600,
            "CDT" => -5 * 3600,
            "MST" => -7 * 3600,
            "MDT" => -6 * 3600,
            "PST" => -8 * 3600,
            "PDT" => -7 * 3600,
            _ => {
                let z = zone.as_bytes();
                if (z.len() == 5) && (z[0] == b'+' || z[0] == b'-') {
                    let sign = if z[0] == b'+' { 1 } else { -1 };
                    let oh: i64 = zone[1..3].parse().ok()?;
                    let om: i64 = zone[3..5].parse().ok()?;
                    sign * (oh * 3600 + om * 60)
                } else {
                    return None;
                }
            }
        };
    }
    let days = days_from_civil(year, month, day);
    Some(days as f64 * 86400.0 + (hour * 3600 + minute * 60 + second) as f64 - offset as f64)
}

/// UTC の UNIX 秒（f64）を Python の datetime.isoformat() 形式にする。
fn iso_format_utc(epoch: f64) -> String {
    let total_micros = (epoch * 1_000_000.0).round() as i64;
    let secs = total_micros.div_euclid(1_000_000);
    let micros = total_micros.rem_euclid(1_000_000);
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let base = format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    );
    if micros != 0 {
        format!("{base}.{micros:06}+00:00")
    } else {
        format!("{base}+00:00")
    }
}

// ---------------------------------------------------------------------
// 最小 XML パーサ（フィード解析用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct XmlNode {
    /// 展開済みタグ名（"{URI}local" または "local"）。
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
    /// 最初の子要素より前のテキスト（ElementTree の .text 相当）。
    text: String,
}

impl XmlNode {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// ElementTree の findtext（見つからなければ None、見つかれば text か ""）。
    fn findtext(&self, path: &str) -> Option<String> {
        let node = self.find_path(path)?;
        Some(node.text.clone())
    }

    fn find_path(&self, path: &str) -> Option<&XmlNode> {
        let mut current = self;
        for step in path.split('/') {
            let (tag, pred) = parse_path_step(step);
            let found = current.children.iter().find(|c| {
                c.tag == tag
                    && match &pred {
                        None => true,
                        Some((name, value)) => c.attr(name) == Some(value.as_str()),
                    }
            })?;
            current = found;
        }
        Some(current)
    }

    fn find_all(&self, path: &str) -> Vec<&XmlNode> {
        let steps: Vec<&str> = path.split('/').collect();
        let (tag, _) = parse_path_step(steps[steps.len() - 1]);
        let mut current: Vec<&XmlNode> = vec![self];
        for step in &steps {
            let (tag, pred) = parse_path_step(step);
            let mut next = Vec::new();
            for node in current {
                for child in &node.children {
                    if child.tag == tag
                        && match &pred {
                            None => true,
                            Some((name, value)) => child.attr(name) == Some(value.as_str()),
                        }
                    {
                        next.push(child);
                    }
                }
            }
            current = next;
        }
        let _ = tag;
        current
    }

    /// ElementTree の iter(tag)（自分自身を含む全子孫）。
    fn iter_tag<'a>(&'a self, tag: &str, out: &mut Vec<&'a XmlNode>) {
        if self.tag == tag {
            out.push(self);
        }
        for child in &self.children {
            child.iter_tag(tag, out);
        }
    }
}

/// "a:link[@rel='alternate']" のようなパス段を (展開タグ名, 属性述語) にする。
fn parse_path_step(step: &str) -> (String, Option<(String, String)>) {
    let (name, pred) = match step.find('[') {
        Some(open) => {
            let inner = &step[open + 1..step.len() - 1]; // [@rel='alternate']
            let inner = inner.strip_prefix('@').unwrap_or(inner);
            let (k, v) = inner.split_once('=').unwrap_or((inner, ""));
            let v = v.trim_matches(|c| c == '\'' || c == '"');
            (&step[..open], Some((k.to_string(), v.to_string())))
        }
        None => (step, None),
    };
    (expand_tag(name), pred)
}

/// プレフィックス付きタグ名を _SNS_NS で {URI}local に展開する。
fn expand_tag(name: &str) -> String {
    if let Some((prefix, local)) = name.split_once(':') {
        for (p, uri) in SNS_NS {
            if p == prefix {
                return format!("{{{uri}}}{local}");
            }
        }
    }
    name.to_string()
}

const SNS_NS: [(&str, &str); 3] = [
    ("a", "http://www.w3.org/2005/Atom"),
    ("yt", "http://www.youtube.com/xml/schemas/2015"),
    ("media", "http://search.yahoo.com/mrss/"),
];

fn xml_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let end = match tail.find(';') {
            Some(e) if e <= 12 => e,
            _ => {
                out.push('&');
                rest = &tail[1..];
                continue;
            }
        };
        let entity = &tail[1..end];
        let decoded = decode_entity(entity);
        match decoded {
            Some(c) => out.push(c),
            None => {
                out.push_str(&tail[..=end]);
            }
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
    }
    if let Some(dec) = entity.strip_prefix('#') {
        return dec.parse::<u32>().ok().and_then(char::from_u32);
    }
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

struct XmlParser {
    chars: Vec<char>,
    pos: usize,
}

impl XmlParser {
    fn peek_str(&self, s: &str) -> bool {
        let target: Vec<char> = s.chars().collect();
        self.chars[self.pos..].starts_with(&target)
    }

    fn skip_until(&mut self, marker: &str) -> Option<()> {
        let target: Vec<char> = marker.chars().collect();
        while self.pos < self.chars.len() {
            if self.chars[self.pos..].starts_with(&target) {
                self.pos += target.len();
                return Some(());
            }
            self.pos += 1;
        }
        None
    }

    fn skip_misc(&mut self) -> Option<()> {
        loop {
            while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
                self.pos += 1;
            }
            if self.peek_str("<?") {
                self.pos += 2;
                self.skip_until("?>")?;
            } else if self.peek_str("<!--") {
                self.pos += 4;
                self.skip_until("-->")?;
            } else if self.peek_str("<!DOCTYPE") || self.peek_str("<!doctype") {
                self.pos += 2;
                self.skip_until(">")?;
            } else {
                return Some(());
            }
        }
    }

    fn parse_name(&mut self) -> Option<String> {
        let start = self.pos;
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            None
        } else {
            Some(self.chars[start..self.pos].iter().collect())
        }
    }

    /// (展開名, ローカル名) を返す。ns_stack は (prefix, uri) の積み重ね。
    fn expand_name(&self, raw: &str, ns_stack: &[(String, String)]) -> String {
        if let Some((prefix, local)) = raw.split_once(':') {
            for (p, uri) in ns_stack.iter().rev() {
                if p == prefix {
                    return format!("{{{uri}}}{local}");
                }
            }
            return raw.to_string();
        }
        for (p, uri) in ns_stack.iter().rev() {
            if p.is_empty() {
                return format!("{{{uri}}}{raw}");
            }
        }
        raw.to_string()
    }

    fn parse_element(&mut self, ns_stack: &mut Vec<(String, String)>) -> Option<XmlNode> {
        if self.chars.get(self.pos) != Some(&'<') {
            return None;
        }
        self.pos += 1;
        let raw_name = self.parse_name()?;
        let mut raw_attrs: Vec<(String, String)> = Vec::new();
        let mut self_closing = false;
        loop {
            while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
                self.pos += 1;
            }
            match self.chars.get(self.pos)? {
                '>' => {
                    self.pos += 1;
                    break;
                }
                '/' => {
                    self.pos += 1;
                    if self.chars.get(self.pos) == Some(&'>') {
                        self.pos += 1;
                        self_closing = true;
                        break;
                    }
                    return None;
                }
                _ => {
                    let attr_name = self.parse_name()?;
                    while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
                        self.pos += 1;
                    }
                    if self.chars.get(self.pos) != Some(&'=') {
                        return None;
                    }
                    self.pos += 1;
                    while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
                        self.pos += 1;
                    }
                    let quote = *self.chars.get(self.pos)?;
                    if quote != '"' && quote != '\'' {
                        return None;
                    }
                    self.pos += 1;
                    let start = self.pos;
                    while self.pos < self.chars.len() && self.chars[self.pos] != quote {
                        self.pos += 1;
                    }
                    let value: String = self.chars[start..self.pos].iter().collect();
                    self.pos += 1;
                    raw_attrs.push((attr_name, xml_unescape(&value)));
                }
            }
        }
        // 名前空間宣言を積む
        let ns_mark = ns_stack.len();
        for (k, v) in &raw_attrs {
            if k == "xmlns" {
                ns_stack.push((String::new(), v.clone()));
            } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                ns_stack.push((prefix.to_string(), v.clone()));
            }
        }
        let tag = self.expand_name(&raw_name, ns_stack);
        let mut attrs = Vec::new();
        for (k, v) in &raw_attrs {
            if k == "xmlns" || k.starts_with("xmlns:") {
                continue;
            }
            // 無接頭辞の属性は名前空間に属さない（ElementTree の意味論）。
            let expanded = if k.contains(':') {
                self.expand_name(k, ns_stack)
            } else {
                k.clone()
            };
            attrs.push((expanded, v.clone()));
        }
        let mut node = XmlNode {
            tag,
            attrs,
            children: Vec::new(),
            text: String::new(),
        };
        if self_closing {
            ns_stack.truncate(ns_mark);
            return Some(node);
        }
        let mut text_buf = String::new();
        let mut first_child_seen = false;
        loop {
            if self.pos >= self.chars.len() {
                return None;
            }
            if self.peek_str("</") {
                self.pos += 2;
                let close = self.parse_name()?;
                while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
                    self.pos += 1;
                }
                if self.chars.get(self.pos) != Some(&'>') || close != raw_name {
                    return None;
                }
                self.pos += 1;
                break;
            } else if self.peek_str("<!--") {
                self.pos += 4;
                self.skip_until("-->")?;
            } else if self.peek_str("<![CDATA[") {
                self.pos += 9;
                let start = self.pos;
                self.skip_until("]]>")?;
                let content: String = self.chars[start..self.pos - 3].iter().collect();
                if !first_child_seen {
                    text_buf.push_str(&content);
                }
            } else if self.peek_str("<?") {
                self.pos += 2;
                self.skip_until("?>")?;
            } else if self.chars.get(self.pos) == Some(&'<') {
                let child = self.parse_element(ns_stack)?;
                node.children.push(child);
                first_child_seen = true;
            } else {
                let start = self.pos;
                while self.pos < self.chars.len() && self.chars[self.pos] != '<' {
                    self.pos += 1;
                }
                let raw_text: String = self.chars[start..self.pos].iter().collect();
                if !first_child_seen {
                    text_buf.push_str(&xml_unescape(&raw_text));
                }
            }
        }
        node.text = text_buf;
        ns_stack.truncate(ns_mark);
        Some(node)
    }
}

fn parse_xml(data: &str) -> Option<XmlNode> {
    let mut parser = XmlParser {
        chars: data.chars().collect(),
        pos: 0,
    };
    // BOM
    if parser.chars.first() == Some(&'\u{FEFF}') {
        parser.pos = 1;
    }
    parser.skip_misc()?;
    let mut ns_stack = Vec::new();
    parser.parse_element(&mut ns_stack)
}

// ---------------------------------------------------------------------
// 基本型と定数
// ---------------------------------------------------------------------

pub const SNS_SECTION: &str = "sns_notify";
pub const SNS_MAX_SUBS: usize = 10;
pub const SNS_MAX_SEEN: usize = 100;
pub const SNS_MAX_SEND_PER_CYCLE: usize = 5;
pub const SNS_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

/// SNS_PLATFORMS の1件分。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformMeta {
    pub label: &'static str,
    pub emoji: &'static str,
    pub color: u32,
    pub noun: &'static str,
    pub open: &'static str,
}

pub fn platform_meta(platform: &str) -> Option<PlatformMeta> {
    match platform {
        "youtube" => Some(PlatformMeta {
            label: "YouTube",
            emoji: "▶️",
            color: 0xFF0000,
            noun: "動画",
            open: "YouTubeで開く",
        }),
        "x" => Some(PlatformMeta {
            label: "X",
            emoji: "𝕏",
            color: 0xFFFFFF,
            noun: "ポスト",
            open: "Xで開く",
        }),
        "github" => Some(PlatformMeta {
            label: "GitHub",
            emoji: "🐙",
            color: 0x24292F,
            noun: "更新",
            open: "GitHubで開く",
        }),
        "rss" => Some(PlatformMeta {
            label: "RSS",
            emoji: "📰",
            color: 0xF26522,
            noun: "記事",
            open: "記事を開く",
        }),
        _ => None,
    }
}

/// SNS_GITHUB_KINDS（挿入順: prs / issues / commits）。
pub const GITHUB_KINDS: [(&str, &str); 3] =
    [("prs", "PR"), ("issues", "Issue"), ("commits", "コミット")];

/// 管理者にそのまま見せてよい取得・設定エラー。
#[derive(Debug, Clone, PartialEq)]
pub struct SnsError(pub String);

impl std::fmt::Display for SnsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// ポスト自身の添付メディア（X）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SnsMedia {
    /// "photo" | "video"
    pub kind: String,
    pub url: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SnsItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub published: Option<String>,
    pub thumbnail: Option<String>,
    pub live: bool,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub reposts: Option<i64>,
    pub media: Vec<SnsMedia>,
}

// ---------------------------------------------------------------------
// テキスト整形と日時
// ---------------------------------------------------------------------

/// _sns_text: <br> を改行にし、タグを除き、エンティティを復号して strip。
pub fn sns_text(value: Option<&str>) -> String {
    let text = value.unwrap_or("");
    // <br\s*/?> （大小文字不問）→ \n
    let mut stage = String::with_capacity(text.len());
    {
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '<' {
                let mut j = i + 1;
                let mut name = String::new();
                while j < chars.len() && chars[j].is_ascii_alphabetic() {
                    name.push(chars[j]);
                    j += 1;
                }
                if name.eq_ignore_ascii_case("br") {
                    let mut k = j;
                    while k < chars.len() && chars[k].is_whitespace() {
                        k += 1;
                    }
                    if k < chars.len() && chars[k] == '/' {
                        k += 1;
                    }
                    if k < chars.len() && chars[k] == '>' {
                        stage.push('\n');
                        i = k + 1;
                        continue;
                    }
                }
            }
            stage.push(chars[i]);
            i += 1;
        }
    }
    // <[^>]+> を除去
    let mut out = String::with_capacity(stage.len());
    {
        let chars: Vec<char> = stage.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '<' {
                let mut j = i + 1;
                let mut found = false;
                while j < chars.len() {
                    if chars[j] == '>' {
                        found = true;
                        break;
                    }
                    j += 1;
                }
                if found && j > i + 1 {
                    i = j + 1;
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
    }
    py_trim_owned(&html_unescape(&out))
}

/// html.unescape の近似（数値参照＋主要な名前付き参照）。
fn html_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let end = match tail.find(';') {
            Some(e) if e <= 32 => e,
            _ => {
                out.push('&');
                rest = &tail[1..];
                continue;
            }
        };
        let entity = &tail[1..end];
        match decode_html_entity(entity) {
            Some(s) => out.push_str(&s),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn decode_html_entity(entity: &str) -> Option<String> {
    if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        return u32::from_str_radix(hex, 16)
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string());
    }
    if let Some(dec) = entity.strip_prefix('#') {
        return dec
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string());
    }
    let s = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{00A0}",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "hellip" => "…",
        "mdash" => "—",
        "ndash" => "–",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "laquo" => "«",
        "raquo" => "»",
        "times" => "×",
        "divide" => "÷",
        "plusmn" => "±",
        "deg" => "°",
        "micro" => "µ",
        "para" => "¶",
        "middot" => "·",
        "bull" => "•",
        "dagger" => "†",
        "permil" => "‰",
        "euro" => "€",
        "pound" => "£",
        "yen" => "¥",
        "cent" => "¢",
        "sect" => "§",
        "uml" => "¨",
        "ordf" => "ª",
        "ordm" => "º",
        "iexcl" => "¡",
        "iquest" => "¿",
        "szlig" => "ß",
        "agrave" => "à",
        "eacute" => "é",
        "ccedil" => "ç",
        "ntilde" => "ñ",
        "auml" => "ä",
        "ouml" => "ö",
        "uuml" => "ü",
        _ => return None,
    };
    Some(s.to_string())
}

/// ISO8601 / RFC822 の日時文字列をUNIX秒にする。解釈できなければNone。
pub fn sns_epoch(value: Option<&str>) -> Option<i64> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    let trimmed = py_trim(value);
    let parsed =
        parse_iso8601_f64(&trimmed.replace('Z', "+00:00")).or_else(|| parse_rfc822_f64(trimmed))?;
    Some(parsed as i64)
}

// ---------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------

/// GitHub通知の種類ごとのオン/オフ。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GithubOptions {
    pub prs: bool,
    pub issues: bool,
    pub commits: bool,
}

pub fn default_github_options() -> GithubOptions {
    GithubOptions {
        prs: true,
        issues: true,
        commits: true,
    }
}

/// 欠けた種類はオンとして扱う。bool でない値は無視する。
pub fn normalize_github_options(raw: Option<&Json>) -> GithubOptions {
    let mut options = default_github_options();
    if let Some(Json::Obj(_)) = raw {
        for (kind, slot) in [
            ("prs", &mut options.prs),
            ("issues", &mut options.issues),
            ("commits", &mut options.commits),
        ] {
            if let Some(Json::Bool(b)) = raw.and_then(|r| r.get(kind)) {
                *slot = *b;
            }
        }
    }
    options
}

fn gh_owner_ok(owner: &str) -> bool {
    // [A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?
    let chars: Vec<char> = owner.chars().collect();
    if chars.is_empty() || chars.len() > 39 {
        return false;
    }
    if !chars[0].is_ascii_alphanumeric() {
        return false;
    }
    if chars.len() == 1 {
        return true;
    }
    if !chars[chars.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    chars[1..chars.len() - 1]
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || *c == '-')
}

fn gh_repo_ok(repo: &str) -> bool {
    // [A-Za-z0-9._-]{1,100}
    let n = repo.chars().count();
    (1..=100).contains(&n)
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// owner/repo 形式またはGitHubのリポジトリURLを owner/repo に正規化する。
pub fn parse_github_repo(raw: &str) -> Result<String, SnsError> {
    let text = py_trim(raw);
    // ^(?:https?://)?(?:www\.)?github\.com/([^/\s]+)/([^/\s#?]+)(?:[/?#].*)?$ （大小文字不問）
    let lower = text.to_ascii_lowercase();
    let after_host = ["https://", "http://", ""]
        .iter()
        .find_map(|scheme| {
            let rest = lower.strip_prefix(scheme)?;
            let rest = rest.strip_prefix("www.").unwrap_or(rest);
            rest.strip_prefix("github.com/")
        })
        .and_then(|rest_lower| {
            // 元文字列側の対応位置を取り直す
            let offset = text.len() - rest_lower.len();
            let rest = &text[offset..];
            let (owner, tail) = rest.split_once('/')?;
            if owner.is_empty() || owner.chars().any(|c| c.is_whitespace()) {
                return None;
            }
            let repo_end = tail.find(['/', '?', '#']).unwrap_or(tail.len());
            let repo = &tail[..repo_end];
            if repo.is_empty() || repo.chars().any(|c| c.is_whitespace()) {
                return None;
            }
            Some((owner.to_string(), repo.to_string()))
        });
    let (owner, repo_raw) = match after_host {
        Some(pair) => pair,
        None => {
            let parts: Vec<&str> = text.split('/').collect();
            if parts.len() != 2 {
                return Err(SnsError(
                    "リポジトリを owner/repo の形式か、GitHubのリポジトリURLで入力してください。"
                        .to_string(),
                ));
            }
            (parts[0].to_string(), parts[1].to_string())
        }
    };
    let repo = repo_raw
        .strip_suffix(".git")
        .unwrap_or(&repo_raw)
        .to_string();
    if !gh_owner_ok(&owner) || !gh_repo_ok(&repo) || repo == "." || repo == ".." {
        return Err(SnsError(
            "リポジトリ名の形式が正しくありません（例: deshihito/BOT）。".to_string(),
        ));
    }
    Ok(format!("{owner}/{repo}"))
}

fn json_int_strict(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// Pull requests 一覧を作成されたPRの通知アイテムにする。
pub fn github_items_from_pulls(pulls: Option<&Json>, full_name: &str) -> Vec<SnsItem> {
    let mut items = Vec::new();
    for pr in pulls.and_then(|p| p.as_arr()).into_iter().flatten() {
        if !matches!(pr, Json::Obj(_)) {
            continue;
        }
        let number = match json_int_strict(pr.get("number")) {
            Some(n) => n,
            None => continue,
        };
        let title = py_trim_owned(&py_str_or(pr.get("title"), ""));
        let published = match pr.get("created_at") {
            Some(Json::Str(s)) => Some(s.clone()),
            _ => None,
        };
        items.push(SnsItem {
            id: format!("gh:pr:{number}"),
            title: format!("新しいPR #{number}: {title}"),
            url: py_str_or(
                pr.get("html_url"),
                &format!("https://github.com/{full_name}/pull/{number}"),
            ),
            author: full_name.to_string(),
            published,
            ..Default::default()
        });
    }
    items
}

/// Issues 一覧を作成されたIssueの通知アイテムにする（PRは除く）。
pub fn github_items_from_issues(issues: Option<&Json>, full_name: &str) -> Vec<SnsItem> {
    let mut items = Vec::new();
    for issue in issues.and_then(|p| p.as_arr()).into_iter().flatten() {
        if !matches!(issue, Json::Obj(_)) || issue.get("pull_request").is_some() {
            continue;
        }
        let number = match json_int_strict(issue.get("number")) {
            Some(n) => n,
            None => continue,
        };
        let title = py_trim_owned(&py_str_or(issue.get("title"), ""));
        let published = match issue.get("created_at") {
            Some(Json::Str(s)) => Some(s.clone()),
            _ => None,
        };
        items.push(SnsItem {
            id: format!("gh:issue:{number}"),
            title: format!("新しいIssue #{number}: {title}"),
            url: py_str_or(
                issue.get("html_url"),
                &format!("https://github.com/{full_name}/issues/{number}"),
            ),
            author: full_name.to_string(),
            published,
            ..Default::default()
        });
    }
    items
}

/// Commits 一覧を push されたコミットの通知アイテムにする。
pub fn github_items_from_commits(commits: Option<&Json>, full_name: &str) -> Vec<SnsItem> {
    let mut items = Vec::new();
    for row in commits.and_then(|p| p.as_arr()).into_iter().flatten() {
        if !matches!(row, Json::Obj(_)) {
            continue;
        }
        let sha = py_trim_owned(&py_str_or(row.get("sha"), ""));
        if sha.is_empty() {
            continue;
        }
        let commit = row.get("commit").filter(|c| matches!(c, Json::Obj(_)));
        let message = py_str_or(commit.and_then(|c| c.get("message")), "");
        let lines: Vec<&str> = py_trim(&message).lines().collect();
        let first_line = lines.first().copied().unwrap_or("");
        let stamp = commit
            .and_then(|c| c.get("committer"))
            .filter(|c| matches!(c, Json::Obj(_)));
        let mut published = stamp.and_then(|s| s.get("date")).cloned();
        if !matches!(published, Some(Json::Str(_))) {
            let author = commit
                .and_then(|c| c.get("author"))
                .filter(|c| matches!(c, Json::Obj(_)));
            published = author.and_then(|a| a.get("date")).cloned();
        }
        let published = match published {
            Some(Json::Str(s)) => Some(s),
            _ => None,
        };
        let title_first = if first_line.is_empty() {
            py_truncate(&sha, 7)
        } else {
            first_line.to_string()
        };
        items.push(SnsItem {
            id: format!("gh:commit:{sha}"),
            title: format!("新しいコミット: {title_first}"),
            url: py_str_or(
                row.get("html_url"),
                &format!("https://github.com/{full_name}/commit/{sha}"),
            ),
            author: full_name.to_string(),
            published,
            ..Default::default()
        });
    }
    items
}

// ---------------------------------------------------------------------
// フィード解析
// ---------------------------------------------------------------------

/// findtext の `or` 連鎖用: 値が空でない場合だけ Some。
fn ft(node: &XmlNode, path: &str) -> Option<String> {
    node.findtext(path)
}

fn ft_nonempty(node: &XmlNode, path: &str) -> Option<String> {
    node.findtext(path).filter(|s| !s.is_empty())
}

pub fn parse_youtube_feed(data: &str) -> Result<(String, Vec<SnsItem>), SnsError> {
    let root = parse_xml(data)
        .ok_or_else(|| SnsError("YouTubeのフィードを解析できませんでした。".to_string()))?;
    let name = {
        let author = ft(&root, "a:author/a:name").unwrap_or_default();
        let author = if author.is_empty() {
            ft(&root, "a:title").unwrap_or_default()
        } else {
            author
        };
        py_trim_owned(&author)
    };
    let mut items = Vec::new();
    for entry in root.find_all("a:entry") {
        let video_id = py_trim_owned(&ft(entry, "yt:videoId").unwrap_or_default());
        if video_id.is_empty() {
            continue;
        }
        let link = entry
            .find_path("a:link[@rel='alternate']")
            .and_then(|el| el.attr("href"))
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={video_id}"));
        let thumb = entry.find_path("media:group/media:thumbnail");
        let thumb_url = thumb
            .and_then(|el| el.attr("url"))
            .unwrap_or("")
            .to_string();
        let star = entry.find_path("media:group/media:community/media:starRating");
        let is_live = thumb_url.contains("_live") || star.is_none();
        let thumbnail = if thumb_url.is_empty() {
            format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
        } else {
            thumb_url
        };
        items.push(SnsItem {
            id: video_id.clone(),
            title: py_trim_owned(&ft(entry, "a:title").unwrap_or_default()),
            url: link,
            author: name.clone(),
            published: ft(entry, "a:published"),
            thumbnail: Some(thumbnail),
            live: is_live,
            ..Default::default()
        });
    }
    Ok((name, items))
}

/// YouTube新着をライブ/通常動画の設定で振り分ける。
pub fn sns_youtube_kind_allowed(item: &SnsItem, live_enabled: bool, uploads_enabled: bool) -> bool {
    if item.live {
        live_enabled
    } else {
        uploads_enabled
    }
}

/// RSS 2.0フィードを解析する（クエスト等のRSS取得で共用）。
pub fn parse_rss_feed(data: &str) -> Result<(String, Vec<SnsItem>), SnsError> {
    let root =
        parse_xml(data).ok_or_else(|| SnsError("RSSを解析できませんでした。".to_string()))?;
    let channel_title = sns_text(ft(&root, "channel/title").as_deref());
    let mut items = Vec::new();
    let mut nodes = Vec::new();
    root.iter_tag("item", &mut nodes);
    for node in nodes {
        let link = py_trim_owned(&ft(node, "link").unwrap_or_default());
        let guid = py_trim_owned(&ft(node, "guid").unwrap_or_else(|| link.clone()));
        let item_id = status_id(&link)
            .or_else(|| status_id(&guid))
            .unwrap_or_else(|| guid.clone());
        if item_id.is_empty() {
            continue;
        }
        let desc = sns_text(ft(node, "description").as_deref());
        let text = if desc.is_empty() {
            sns_text(ft(node, "title").as_deref())
        } else {
            desc
        };
        items.push(SnsItem {
            id: item_id,
            title: text,
            url: link,
            author: channel_title.clone(),
            published: ft(node, "pubDate"),
            ..Default::default()
        });
    }
    Ok((channel_title, items))
}

/// /status/(\d+) の検索（最初に見つかった数字列）。
fn status_id(text: &str) -> Option<String> {
    let marker = "/status/";
    let pos = text.find(marker)? + marker.len();
    let digits: String = text[pos..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

/// 汎用RSSのフィードURLを検証して返す (http/https のみ)。
pub fn normalize_rss_url(raw: &str) -> Result<String, SnsError> {
    let text = py_trim(raw);
    if text.chars().count() > 500 {
        return Err(SnsError("URLが長すぎます。".to_string()));
    }
    let (scheme, rest) = match text.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => {
            return Err(SnsError(
                "フィードのURL (http/https) を入力してください。".to_string(),
            ))
        }
    };
    let host = rest.split(['/', '?', '#', '@']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    if (scheme != "http" && scheme != "https") || host.is_empty() {
        return Err(SnsError(
            "フィードのURL (http/https) を入力してください。".to_string(),
        ));
    }
    Ok(text.to_string())
}

/// 汎用RSS: RSS 2.0 と Atom の両形式を解析する。
pub fn parse_generic_feed(data: &str) -> Result<(String, Vec<SnsItem>), SnsError> {
    let root =
        parse_xml(data).ok_or_else(|| SnsError("フィードを解析できませんでした。".to_string()))?;
    if root.tag.ends_with("}feed") || root.tag == "feed" {
        let title = py_trim_owned(&ft(&root, "a:title").unwrap_or_default());
        let mut items = Vec::new();
        for entry in root.find_all("a:entry") {
            let link_el = entry
                .find_path("a:link[@rel='alternate']")
                .or_else(|| entry.find_path("a:link"));
            let link = link_el
                .and_then(|el| el.attr("href"))
                .unwrap_or("")
                .to_string();
            let id_raw = ft(entry, "a:id").unwrap_or_default();
            let item_id = py_trim_owned(if id_raw.is_empty() { &link } else { &id_raw });
            if item_id.is_empty() {
                continue;
            }
            let title_text = py_truncate(&sns_text(ft(entry, "a:title").as_deref()), 300);
            let title_text = if title_text.is_empty() {
                py_truncate(&sns_text(ft(entry, "a:summary").as_deref()), 300)
            } else {
                title_text
            };
            let published = ft_nonempty(entry, "a:published").or_else(|| ft(entry, "a:updated"));
            items.push(SnsItem {
                id: py_truncate(&item_id, 300),
                title: title_text,
                url: link,
                author: title.clone(),
                published,
                ..Default::default()
            });
        }
        return Ok((title, items));
    }
    let channel_title = sns_text(ft(&root, "channel/title").as_deref());
    let mut items = Vec::new();
    let mut nodes = Vec::new();
    root.iter_tag("item", &mut nodes);
    for node in nodes {
        let link = py_trim_owned(&ft(node, "link").unwrap_or_default());
        let guid = py_trim_owned(&ft(node, "guid").unwrap_or_else(|| link.clone()));
        if guid.is_empty() {
            continue;
        }
        let item_title = sns_text(ft(node, "title").as_deref());
        let item_title = if item_title.is_empty() {
            sns_text(ft(node, "description").as_deref())
        } else {
            item_title
        };
        items.push(SnsItem {
            id: py_truncate(&guid, 300),
            title: py_truncate(&item_title, 300),
            url: link,
            author: channel_title.clone(),
            published: ft(node, "pubDate"),
            ..Default::default()
        });
    }
    Ok((channel_title, items))
}

// ---------------------------------------------------------------------
// X（FxTwitter）
// ---------------------------------------------------------------------

fn x_user_ok(name: &str) -> bool {
    let n = name.chars().count();
    (1..=15).contains(&n) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn parse_x_username(raw: &str) -> Result<String, SnsError> {
    let raw = py_trim(raw);
    // ^(?:https?://)?(?:www\.|mobile\.)?(?:x|twitter)\.com/@?([A-Za-z0-9_]{1,15})(?:[/?#].*)?$ （大小文字不問）
    let lower = raw.to_ascii_lowercase();
    let name = if !raw.is_ascii() {
        raw.trim_start_matches('@').to_string()
    } else {
        ["https://", "http://", ""]
            .iter()
            .find_map(|scheme| {
                let rest = lower.strip_prefix(scheme)?;
                let rest = rest
                    .strip_prefix("www.")
                    .or_else(|| rest.strip_prefix("mobile."))
                    .unwrap_or(rest);
                let rest = rest
                    .strip_prefix("x.com/")
                    .or_else(|| rest.strip_prefix("twitter.com/"))?;
                let rest = rest.strip_prefix('@').unwrap_or(rest);
                let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
                let candidate = &rest[..end];
                let tail = &rest[end..];
                if candidate.is_empty()
                    || !candidate
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    || candidate.chars().count() > 15
                {
                    return None;
                }
                // 末尾は [/?#].* のみ許す（end の位置で区切れているので常に成立）
                let _ = tail;
                // 元文字列から大文字小文字を保って取り直す
                let offset = raw.len() - rest.len();
                Some(raw[offset..offset + end].to_string())
            })
            .unwrap_or_else(|| raw.trim_start_matches('@').to_string())
    };
    if !x_user_ok(&name) {
        return Err(SnsError(
            "Xのユーザー名（@名前）またはプロフィールURLを入力してください。".to_string(),
        ));
    }
    Ok(name)
}

/// 既読ID列から X の since_id（最大の数値ID文字列）を返す。
pub fn sns_x_since_id(seen: &[String]) -> Option<String> {
    let mut best: Option<(&String, i64)> = None;
    for s in seen {
        if let Some(v) = py_digit_value(s) {
            let better = match best {
                None => true,
                Some((_, bv)) => v > bv,
            };
            if better {
                best = Some((s, v));
            }
        }
    }
    best.map(|(s, _)| s.clone())
}

/// FxTwitter のプロフィール応答を (ユーザーID, 表示名) に変換する。
pub fn parse_fx_profile(
    payload: Option<&Json>,
    username: &str,
) -> Result<(String, String), SnsError> {
    let payload = match payload {
        Some(p @ Json::Obj(_)) if json_int_strict(p.get("code")) == Some(200) => p,
        _ => {
            return Err(SnsError(
                "Xのアカウント情報を取得できませんでした。".to_string(),
            ))
        }
    };
    let user = payload.get("user").filter(|u| matches!(u, Json::Obj(_)));
    let user = match user {
        Some(u) => u,
        None => return Err(SnsError(format!("@{username} が見つかりませんでした。"))),
    };
    if matches!(user.get("protected"), Some(Json::Bool(true))) {
        return Err(SnsError(format!(
            "@{username} は鍵アカウントのため、ポストを取得できません。"
        )));
    }
    let uid = py_str_or(user.get("id"), "");
    let name_raw = py_trim_owned(&py_str_or(user.get("name"), ""));
    let name = if name_raw.is_empty() {
        format!("@{username}")
    } else {
        name_raw
    };
    Ok((uid, name))
}

/// FxTwitter の指標値。非負の整数の場合のみ採用する。
fn fx_count(row: &Json, key: &str) -> Option<i64> {
    match row.get(key) {
        Some(Json::Int(n)) if *n >= 0 => Some(*n),
        _ => None,
    }
}

/// ポスト自身の添付メディアを取り出す。
fn fx_media(row: &Json) -> Vec<SnsMedia> {
    let mut found = Vec::new();
    let media = row.get("media").filter(|m| matches!(m, Json::Obj(_)));
    let all = media.and_then(|m| m.get("all")).and_then(|a| a.as_arr());
    for entry in all.into_iter().flatten() {
        if !matches!(entry, Json::Obj(_)) {
            continue;
        }
        let url = match entry.get("url") {
            Some(Json::Str(s)) if s.starts_with("http://") || s.starts_with("https://") => {
                s.clone()
            }
            _ => continue,
        };
        match entry.get("type").and_then(|t| t.as_str()) {
            Some("photo") => found.push(SnsMedia {
                kind: "photo".to_string(),
                url,
                thumbnail: None,
            }),
            Some("video") | Some("gif") => {
                let thumb = match entry.get("thumbnail_url") {
                    Some(Json::Str(s)) if s.starts_with("http://") || s.starts_with("https://") => {
                        Some(s.clone())
                    }
                    _ => None,
                };
                found.push(SnsMedia {
                    kind: "video".to_string(),
                    url,
                    thumbnail: thumb,
                });
            }
            _ => {}
        }
    }
    found
}

fn format_with_commas(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// X ポストの指標行。指標が未取得、または全部 0 のときは None。
pub fn sns_metrics_text(item: &SnsItem) -> Option<String> {
    let mut parts = Vec::new();
    for (emoji, value) in [("👁", item.views), ("❤️", item.likes), ("🔁", item.reposts)] {
        if let Some(v) = value {
            parts.push(format!("{emoji} {}", format_with_commas(v)));
        }
    }
    if parts.is_empty() {
        return None;
    }
    let any_nonzero = [item.views, item.likes, item.reposts]
        .iter()
        .any(|v| matches!(v, Some(n) if *n != 0));
    if !any_nonzero {
        return None;
    }
    Some(format!("-# {}", parts.join(" · ")))
}

/// FxTwitter の statuses 応答を、本人のポストのみに絞って SnsItem 化する。
pub fn parse_fx_statuses(payload: Option<&Json>, username: &str) -> Result<Vec<SnsItem>, SnsError> {
    let payload = match payload {
        Some(p @ Json::Obj(_)) if json_int_strict(p.get("code")) == Some(200) => p,
        _ => {
            return Err(SnsError(
                "Xのポスト一覧を取得できませんでした。".to_string(),
            ))
        }
    };
    let owner = username.to_lowercase();
    let mut items = Vec::new();
    let results = payload.get("results").and_then(|r| r.as_arr());
    for row in results.into_iter().flatten() {
        if !matches!(row, Json::Obj(_)) {
            continue;
        }
        let author = row.get("author").filter(|a| matches!(a, Json::Obj(_)));
        let screen = py_str_or(author.and_then(|a| a.get("screen_name")), "");
        if screen.to_lowercase() != owner {
            continue;
        }
        if row.get("reposted_by").map(|v| v.truthy()).unwrap_or(false) {
            continue;
        }
        if let Some(replying_to) = row.get("replying_to").filter(|r| matches!(r, Json::Obj(_))) {
            let target = py_str_or(replying_to.get("screen_name"), "");
            if !target.is_empty() && target.to_lowercase() != owner {
                continue;
            }
        }
        let post_id = py_str_or(row.get("id"), "");
        if post_id.is_empty() {
            continue;
        }
        let published = match row.get("created_timestamp") {
            Some(Json::Int(n)) => Some(iso_format_utc(*n as f64)),
            Some(Json::Num(n)) => Some(iso_format_utc(*n)),
            _ => match row.get("created_at") {
                Some(Json::Str(s)) => Some(s.clone()),
                _ => None,
            },
        };
        items.push(SnsItem {
            id: post_id.clone(),
            title: py_str_or(row.get("text"), ""),
            url: py_str_or(
                row.get("url"),
                &format!("https://x.com/{username}/status/{post_id}"),
            ),
            author: screen,
            published,
            views: fx_count(row, "views"),
            likes: fx_count(row, "likes"),
            reposts: fx_count(row, "reposts"),
            media: fx_media(row),
            ..Default::default()
        });
    }
    Ok(items)
}

// ---------------------------------------------------------------------
// 設定の整形と巡回計画
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct SnsSub {
    pub platform: String,
    pub key: String,
    pub name: String,
    pub uid: Option<String>,
    pub seen: Vec<String>,
    pub error: Option<String>,
    pub options: GithubOptions,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnsSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub role_id: Option<i64>,
    pub live_role_id: Option<i64>,
    pub live_enabled: bool,
    pub uploads_enabled: bool,
    pub subs: Vec<SnsSub>,
}

/// get_sns_settings: 保存済みセクション（Json）を整形済み設定にする。
/// raw が dict でなければ未設定として扱う。
pub fn get_sns_settings(raw: Option<&Json>) -> SnsSettings {
    let raw = raw.filter(|r| matches!(r, Json::Obj(_)));
    let get = |key: &str| raw.and_then(|r| r.get(key));
    let bool_or = |key: &str, default: bool| match get(key) {
        Some(Json::Bool(b)) => *b,
        _ => default,
    };
    let mut subs = Vec::new();
    if let Some(list) = get("subs").and_then(|s| s.as_arr()) {
        for item in list {
            if !matches!(item, Json::Obj(_)) {
                continue;
            }
            let platform = match item.get("platform") {
                Some(Json::Str(s)) if platform_meta(s).is_some() => s.clone(),
                _ => continue,
            };
            let key = match item.get("key") {
                Some(Json::Str(s)) if !s.is_empty() => s.clone(),
                _ => continue,
            };
            let mut seen: Vec<String> = Vec::new();
            if let Some(seen_list) = item.get("seen").and_then(|s| s.as_arr()) {
                for s in seen_list {
                    match s {
                        Json::Str(v) => seen.push(v.clone()),
                        Json::Int(v) => seen.push(v.to_string()),
                        _ => {}
                    }
                }
            }
            if seen.len() > SNS_MAX_SEEN {
                seen = seen[seen.len() - SNS_MAX_SEEN..].to_vec();
            }
            let uid = match item.get("uid") {
                Some(Json::Str(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            };
            let error = match item.get("error") {
                Some(Json::Str(s)) if !s.is_empty() => Some(py_truncate(s, 200)),
                _ => None,
            };
            let name = py_truncate(&py_str_or(item.get("name"), &key), 100);
            subs.push(SnsSub {
                platform,
                key,
                name,
                uid,
                seen,
                error,
                options: normalize_github_options(item.get("options")),
            });
        }
    }
    subs.truncate(SNS_MAX_SUBS);
    SnsSettings {
        enabled: bool_or("enabled", false),
        channel_id: support_int(get("channel_id")),
        role_id: support_int(get("role_id")),
        live_role_id: support_int(get("live_role_id")),
        live_enabled: bool_or("live_enabled", true),
        uploads_enabled: bool_or("uploads_enabled", true),
        subs,
    }
}

/// 巡回1回分の新着選定（_sns_poll_guild の純粋部）。
/// 戻り値: (送信するアイテム, 送信対象を含まない seen の土台)。
/// 土台には既読分＋振り分け対象外（YouTube 種別）＋送信上限の
/// あふれ分だけが入る。送信対象は成功した分だけ呼び出し側が
/// [`append_sent_seen`] で追加する。
pub fn plan_poll(
    seen: &[String],
    items: &[SnsItem],
    platform: &str,
    live_enabled: bool,
    uploads_enabled: bool,
) -> (Vec<SnsItem>, Vec<String>) {
    let seen_set: BTreeSet<&str> = seen.iter().map(|s| s.as_str()).collect();
    let mut fresh: Vec<SnsItem> = items
        .iter()
        .filter(|i| !seen_set.contains(i.id.as_str()))
        .cloned()
        .collect();
    fresh.reverse();
    // Python の sort は安定ソート。reverse 済み列に対して epoch 昇順。
    fresh.sort_by_key(|i| sns_epoch(i.published.as_deref()).unwrap_or(0));
    let mut new_seen: Vec<String> = seen.to_vec();
    if platform == "youtube" {
        let (skipped, kept): (Vec<SnsItem>, Vec<SnsItem>) = fresh
            .into_iter()
            .partition(|i| !sns_youtube_kind_allowed(i, live_enabled, uploads_enabled));
        for item in &skipped {
            new_seen.push(item.id.clone());
        }
        fresh = kept;
    }
    if fresh.len() > SNS_MAX_SEND_PER_CYCLE {
        let overflow = fresh.len() - SNS_MAX_SEND_PER_CYCLE;
        for item in &fresh[..overflow] {
            new_seen.push(item.id.clone());
        }
        fresh = fresh[overflow..].to_vec();
    }
    if new_seen.len() > SNS_MAX_SEEN {
        new_seen = new_seen[new_seen.len() - SNS_MAX_SEEN..].to_vec();
    }
    (fresh, new_seen)
}

/// 送信に成功したアイテムの ID を seen へ追加し、上限で切り詰める
/// （Python 版 _sns_poll_guild の送信成功時 seen.append と保存時切り詰め）。
pub fn append_sent_seen(seen: &[String], sent_ids: &[String]) -> Vec<String> {
    let mut next: Vec<String> = seen.to_vec();
    for id in sent_ids {
        next.push(id.clone());
    }
    if next.len() > SNS_MAX_SEEN {
        next = next[next.len() - SNS_MAX_SEEN..].to_vec();
    }
    next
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
    fn github_options_normalize() {
        assert_eq!(
            default_github_options(),
            GithubOptions {
                prs: true,
                issues: true,
                commits: true
            }
        );
        assert_eq!(normalize_github_options(None), default_github_options());
        let raw = j(r#"{"prs": false, "issues": "yes", "commits": true}"#);
        assert_eq!(
            normalize_github_options(Some(&raw)),
            GithubOptions {
                prs: false,
                issues: true,
                commits: true
            }
        );
        let raw = j(r#"{"unknown": false}"#);
        assert_eq!(
            normalize_github_options(Some(&raw)),
            default_github_options()
        );
        let raw = j("[1, 2]");
        assert_eq!(
            normalize_github_options(Some(&raw)),
            default_github_options()
        );
    }

    #[test]
    fn github_repo_parse() {
        let ok = [
            ("deshihito/BOT", "deshihito/BOT"),
            ("  owner/repo.git ", "owner/repo"),
            ("https://github.com/owner/repo", "owner/repo"),
            ("http://www.github.com/owner/repo/issues", "owner/repo"),
            ("github.com/owner/repo#frag", "owner/repo"),
            ("good-name/repo_name.py", "good-name/repo_name.py"),
            ("o/r", "o/r"),
        ];
        for (input, expected) in ok {
            assert_eq!(parse_github_repo(input).unwrap(), expected, "{input}");
        }
        let err1 = "リポジトリを owner/repo の形式か、GitHubのリポジトリURLで入力してください。";
        for input in ["owner", "a/b/c", ""] {
            assert_eq!(parse_github_repo(input).unwrap_err().0, err1, "{input}");
        }
        let err2 = "リポジトリ名の形式が正しくありません（例: deshihito/BOT）。";
        for input in ["-bad/repo", "owner/.", "owner/.."] {
            assert_eq!(parse_github_repo(input).unwrap_err().0, err2, "{input}");
        }
    }

    #[test]
    fn github_items_builders() {
        let pulls = j(r#"[
            {"number": 12, "title": " Fix bug ", "html_url": "https://github.com/o/r/pull/12", "created_at": "2026-01-02T03:04:05Z"},
            {"number": true, "title": "bool"},
            {"number": "13", "title": "str"},
            {"title": "no number"},
            {"number": 3, "title": null, "created_at": 123},
            "notdict"
        ]"#);
        let items = github_items_from_pulls(Some(&pulls), "o/r");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "gh:pr:12");
        assert_eq!(items[0].title, "新しいPR #12: Fix bug");
        assert_eq!(items[0].url, "https://github.com/o/r/pull/12");
        assert_eq!(items[0].published.as_deref(), Some("2026-01-02T03:04:05Z"));
        assert_eq!(items[1].id, "gh:pr:3");
        assert_eq!(items[1].title, "新しいPR #3: ");
        assert_eq!(items[1].url, "https://github.com/o/r/pull/3");
        assert_eq!(items[1].published, None);
        assert!(github_items_from_pulls(None, "o/r").is_empty());

        let issues = j(r#"[
            {"number": 5, "title": "Bug", "html_url": "https://github.com/o/r/issues/5", "created_at": "2026-01-01T00:00:00Z"},
            {"number": 6, "title": "PR disguised", "pull_request": {"url": "x"}},
            {"number": 7}
        ]"#);
        let items = github_items_from_issues(Some(&issues), "o/r");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "gh:issue:5");
        assert_eq!(items[1].id, "gh:issue:7");
        assert_eq!(items[1].url, "https://github.com/o/r/issues/7");

        let commits = j(r#"[
            {"sha": "abcdef1234567890", "html_url": "https://github.com/o/r/commit/abcdef1",
             "commit": {"message": "feat: add\n\nbody", "committer": {"date": "2026-02-01T00:00:00Z"}, "author": {"date": "2026-01-31T00:00:00Z"}}},
            {"sha": "1234567", "commit": {"message": "", "author": {"date": "2026-01-30T00:00:00Z"}}},
            {"sha": "  ", "commit": {}},
            {"commit": {"message": "no sha"}},
            {"sha": "89abcde", "commit": {"message": "second line only\n", "committer": {"date": 42}, "author": {}}}
        ]"#);
        let items = github_items_from_commits(Some(&commits), "o/r");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "新しいコミット: feat: add");
        assert_eq!(items[0].published.as_deref(), Some("2026-02-01T00:00:00Z"));
        assert_eq!(items[1].title, "新しいコミット: 1234567");
        assert_eq!(items[1].published.as_deref(), Some("2026-01-30T00:00:00Z"));
        assert_eq!(items[2].title, "新しいコミット: second line only");
        assert_eq!(items[2].published, None);
    }

    #[test]
    fn sns_text_and_epoch() {
        assert_eq!(sns_text(Some("<p>Hello<br>World</p>")), "Hello\nWorld");
        assert_eq!(sns_text(Some("a &amp; b &lt;tag&gt;")), "a & b <tag>");
        assert_eq!(sns_text(None), "");
        assert_eq!(sns_text(Some("  spaced  ")), "spaced");
        assert_eq!(sns_text(Some("<br/>line")), "line");
        assert_eq!(sns_text(Some("x<BR>y")), "x\ny");

        assert_eq!(
            sns_epoch(Some("2026-01-02T03:04:05+09:00")),
            Some(1767290645)
        );
        assert_eq!(sns_epoch(Some("2026-01-02T03:04:05Z")), Some(1767323045));
        assert_eq!(
            sns_epoch(Some("Fri, 02 Jan 2026 03:04:05 GMT")),
            Some(1767323045)
        );
        assert_eq!(sns_epoch(Some("2026-01-02 03:04:05")), Some(1767323045));
        assert_eq!(sns_epoch(Some("not a date")), None);
        assert_eq!(sns_epoch(None), None);
        assert_eq!(sns_epoch(Some("")), None);
    }

    const YT_FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns:yt="http://www.youtube.com/xml/schemas/2015" xmlns:media="http://search.yahoo.com/mrss/" xmlns="http://www.w3.org/2005/Atom">
  <title>Channel Title</title>
  <author><name>Author Name</name></author>
  <entry>
    <id>yt:video:vid001</id>
    <yt:videoId>vid001</yt:videoId>
    <title>First Video</title>
    <link rel="alternate" href="https://www.youtube.com/watch?v=vid001"/>
    <published>2026-01-02T03:04:05+00:00</published>
    <media:group>
      <media:thumbnail url="https://i.ytimg.com/vi/vid001/hqdefault.jpg"/>
      <media:community><media:starRating count="10"/></media:community>
    </media:group>
  </entry>
  <entry>
    <yt:videoId>live002</yt:videoId>
    <title>Live Stream</title>
    <published>2026-01-03T00:00:00+00:00</published>
    <media:group>
      <media:thumbnail url="https://i.ytimg.com/vi/live002/hqdefault_live.jpg"/>
    </media:group>
  </entry>
  <entry>
    <title>No ID entry</title>
  </entry>
  <entry>
    <yt:videoId>vid003</yt:videoId>
    <title>No Thumb</title>
  </entry>
</feed>"#;

    #[test]
    fn youtube_feed_parse() {
        let (name, items) = parse_youtube_feed(YT_FEED).unwrap();
        assert_eq!(name, "Author Name");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "vid001");
        assert!(!items[0].live);
        assert_eq!(
            items[0].thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/vid001/hqdefault.jpg")
        );
        assert_eq!(items[0].url, "https://www.youtube.com/watch?v=vid001");
        assert!(items[1].live);
        assert_eq!(
            items[1].thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/live002/hqdefault_live.jpg")
        );
        // サムネイルも starRating も無い通常エントリは live 判定になる（原本仕様）
        assert!(items[2].live);
        assert_eq!(
            items[2].thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/vid003/hqdefault.jpg")
        );
        assert_eq!(
            parse_youtube_feed("<feed><unclosed>").unwrap_err().0,
            "YouTubeのフィードを解析できませんでした。"
        );
        // kind allowed
        let live = SnsItem {
            live: true,
            ..Default::default()
        };
        let upload = SnsItem {
            live: false,
            ..Default::default()
        };
        assert!(sns_youtube_kind_allowed(&live, true, true));
        assert!(!sns_youtube_kind_allowed(&live, false, true));
        assert!(!sns_youtube_kind_allowed(&upload, true, false));
        assert!(sns_youtube_kind_allowed(&upload, true, true));
    }

    const RSS_FEED: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel>
<title>Chan &amp; Title</title>
<item><title>Item One</title><link>https://x.com/foo/status/123456</link><guid>guid-1</guid><description>Desc &lt;b&gt;one&lt;/b&gt;</description><pubDate>Fri, 02 Jan 2026 03:04:05 GMT</pubDate></item>
<item><title>Second</title><link>https://example.com/post/9</link><description></description></item>
<item><link>https://example.com/only-link</link></item>
<item><title>No link no guid</title></item>
</channel></rss>"#;

    #[test]
    fn rss_feed_parse() {
        let (name, items) = parse_rss_feed(RSS_FEED).unwrap();
        assert_eq!(name, "Chan & Title");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "123456");
        assert_eq!(items[0].title, "Desc one");
        assert_eq!(
            items[0].published.as_deref(),
            Some("Fri, 02 Jan 2026 03:04:05 GMT")
        );
        assert_eq!(items[1].id, "https://example.com/post/9");
        assert_eq!(items[1].title, "Second");
        assert_eq!(items[2].id, "https://example.com/only-link");
        assert_eq!(items[2].title, "");
        assert_eq!(
            parse_rss_feed("not xml").unwrap_err().0,
            "RSSを解析できませんでした。"
        );
        // 汎用パーサでも同じ3件（id は guid 優先）
        let (name2, items2) = parse_generic_feed(RSS_FEED).unwrap();
        assert_eq!(name2, "Chan & Title");
        assert_eq!(items2.len(), 3);
        assert_eq!(items2[0].id, "guid-1");
        assert_eq!(items2[0].title, "Item One");
    }

    #[test]
    fn generic_atom_parse() {
        let atom = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>Atom Title</title>
<entry><id>urn:1</id><title>Entry One</title><link href="https://example.com/1"/><published>2026-01-01T00:00:00Z</published></entry>
<entry><id></id><title>Empty id with link</title><link rel="alternate" href="https://example.com/2"/><summary>Sum text</summary><updated>2026-01-02T00:00:00Z</updated></entry>
<entry><title>No id no link</title></entry>
</feed>"#;
        let (name, items) = parse_generic_feed(atom).unwrap();
        assert_eq!(name, "Atom Title");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "urn:1");
        assert_eq!(items[0].title, "Entry One");
        assert_eq!(items[0].published.as_deref(), Some("2026-01-01T00:00:00Z"));
        assert_eq!(items[1].id, "https://example.com/2");
        assert_eq!(items[1].title, "Empty id with link");
        assert_eq!(items[1].published.as_deref(), Some("2026-01-02T00:00:00Z"));
    }

    #[test]
    fn rss_url_and_x_username() {
        assert_eq!(
            normalize_rss_url("https://example.com/feed.xml").unwrap(),
            "https://example.com/feed.xml"
        );
        assert_eq!(
            normalize_rss_url("  http://a.b/rss ").unwrap(),
            "http://a.b/rss"
        );
        for bad in ["ftp://x/y", "example.com/feed", "", "https://"] {
            assert_eq!(
                normalize_rss_url(bad).unwrap_err().0,
                "フィードのURL (http/https) を入力してください。",
                "{bad}"
            );
        }
        let long = format!("https://example.com/{}", "a".repeat(500));
        assert_eq!(normalize_rss_url(&long).unwrap_err().0, "URLが長すぎます。");

        let ok = [
            ("@foo_bar", "foo_bar"),
            ("foo", "foo"),
            ("https://x.com/FooBar", "FooBar"),
            ("https://twitter.com/foo/", "foo"),
            ("https://mobile.x.com/@foo?x=1", "foo"),
            ("@@foo", "foo"),
        ];
        for (input, expected) in ok {
            assert_eq!(parse_x_username(input).unwrap(), expected, "{input}");
        }
        for bad in [
            "bad name!",
            "aaaaaaaaaaaaaaaa",
            "",
            "https://example.com/foo",
        ] {
            assert_eq!(
                parse_x_username(bad).unwrap_err().0,
                "Xのユーザー名（@名前）またはプロフィールURLを入力してください。",
                "{bad}"
            );
        }
        assert_eq!(sns_x_since_id(&[]), None);
        assert_eq!(sns_x_since_id(&["abc".into()]), None);
        assert_eq!(
            sns_x_since_id(&["100".into(), "99".into(), "1000".into()]),
            Some("1000".to_string())
        );
        assert_eq!(
            sns_x_since_id(&["007".into(), "7".into()]),
            Some("007".to_string())
        );
    }

    #[test]
    fn fx_profile_and_statuses() {
        let p = j(r#"{"code": 200, "user": {"id": 12345, "name": " Foo ", "protected": false}}"#);
        assert_eq!(
            parse_fx_profile(Some(&p), "foo").unwrap(),
            ("12345".into(), "Foo".into())
        );
        let p = j(r#"{"code": 200, "user": {"id": "999", "name": "", "protected": false}}"#);
        assert_eq!(
            parse_fx_profile(Some(&p), "foo").unwrap(),
            ("999".into(), "@foo".into())
        );
        let p = j(r#"{"code": 404, "user": {}}"#);
        assert_eq!(
            parse_fx_profile(Some(&p), "foo").unwrap_err().0,
            "Xのアカウント情報を取得できませんでした。"
        );
        let p = j(r#"{"code": 200, "user": {"protected": true}}"#);
        assert_eq!(
            parse_fx_profile(Some(&p), "foo").unwrap_err().0,
            "@foo は鍵アカウントのため、ポストを取得できません。"
        );
        let p = j(r#"{"code": 200}"#);
        assert_eq!(
            parse_fx_profile(Some(&p), "foo").unwrap_err().0,
            "@foo が見つかりませんでした。"
        );

        let payload = j(r#"{"code": 200, "results": [
            {"id": "100", "text": "hello", "url": "https://x.com/foo/status/100",
             "author": {"screen_name": "Foo"}, "created_timestamp": 1767225600,
             "views": 1200, "likes": 0, "reposts": 3,
             "media": {"all": [
                 {"type": "photo", "url": "https://img.example/p.jpg"},
                 {"type": "video", "url": "https://img.example/v.mp4", "thumbnail_url": "https://img.example/t.jpg"},
                 {"type": "gif", "url": "https://img.example/g.mp4", "thumbnail_url": "ftp://bad"},
                 {"type": "photo", "url": "notaurl"},
                 {"type": "other", "url": "https://img.example/o.jpg"},
                 "junk"
             ]}},
            {"id": "101", "text": "other author", "author": {"screen_name": "bar"}},
            {"id": "102", "text": "repost", "author": {"screen_name": "foo"}, "reposted_by": {"screen_name": "foo"}},
            {"id": "103", "text": "reply to other", "author": {"screen_name": "foo"}, "replying_to": {"screen_name": "someone"}},
            {"id": "104", "text": "self reply", "author": {"screen_name": "FOO"}, "replying_to": {"screen_name": "foo"},
             "created_at": "Wed Jan 01 00:00:00 +0000 2026", "views": -5, "likes": true},
            {"id": "", "text": "no id", "author": {"screen_name": "foo"}},
            {"text": "no id field", "author": {"screen_name": "foo"}},
            "junk row",
            {"id": "105", "text": null, "author": {"screen_name": "foo"}, "created_timestamp": true}
        ]}"#);
        let items = parse_fx_statuses(Some(&payload), "foo").unwrap();
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["100", "104", "105"]);
        assert_eq!(
            items[0].published.as_deref(),
            Some("2026-01-01T00:00:00+00:00")
        );
        assert_eq!(items[0].views, Some(1200));
        assert_eq!(items[0].likes, Some(0));
        assert_eq!(items[0].media.len(), 3);
        assert_eq!(items[0].media[0].kind, "photo");
        assert_eq!(items[0].media[1].kind, "video");
        assert_eq!(
            items[0].media[1].thumbnail.as_deref(),
            Some("https://img.example/t.jpg")
        );
        assert_eq!(items[0].media[2].thumbnail, None);
        assert_eq!(
            items[1].published.as_deref(),
            Some("Wed Jan 01 00:00:00 +0000 2026")
        );
        assert_eq!(items[1].views, None);
        assert_eq!(items[2].title, "");
        assert_eq!(items[2].published, None);
        let bad = j(r#"{"code": 500}"#);
        assert_eq!(
            parse_fx_statuses(Some(&bad), "foo").unwrap_err().0,
            "Xのポスト一覧を取得できませんでした。"
        );
    }

    #[test]
    fn metrics_text_cases() {
        let mk = |views, likes, reposts| SnsItem {
            views,
            likes,
            reposts,
            ..Default::default()
        };
        assert_eq!(sns_metrics_text(&mk(None, None, None)), None);
        assert_eq!(sns_metrics_text(&mk(Some(0), Some(0), Some(0))), None);
        assert_eq!(
            sns_metrics_text(&mk(Some(1200), Some(0), Some(3))).as_deref(),
            Some("-# 👁 1,200 · ❤️ 0 · 🔁 3")
        );
        assert_eq!(
            sns_metrics_text(&mk(None, Some(5), None)).as_deref(),
            Some("-# ❤️ 5")
        );
        assert_eq!(
            sns_metrics_text(&mk(Some(0), Some(0), Some(7))).as_deref(),
            Some("-# 👁 0 · ❤️ 0 · 🔁 7")
        );
    }

    #[test]
    fn settings_cleaning() {
        let raw = j(r#"{
            "enabled": true, "channel_id": 123, "role_id": "456", "live_role_id": 789,
            "live_enabled": "yes", "uploads_enabled": false,
            "subs": [
                {"platform": "youtube", "key": "UCx", "name": "Chan", "uid": "u1",
                 "seen": [1, "a", true, 2.5], "error": "short",
                 "options": {"prs": false}},
                {"platform": "myspace", "key": "k"},
                {"platform": "x", "key": ""},
                {"platform": "x", "key": "foo"},
                "junk",
                {"platform": "rss", "key": "https://example.com/f"}
            ]
        }"#);
        let s = get_sns_settings(Some(&raw));
        assert!(s.enabled);
        assert_eq!(s.channel_id, Some(123));
        assert_eq!(s.role_id, None);
        assert_eq!(s.live_role_id, Some(789));
        assert!(s.live_enabled);
        assert!(!s.uploads_enabled);
        assert_eq!(s.subs.len(), 3);
        assert_eq!(s.subs[0].seen, ["1", "a"]);
        assert_eq!(s.subs[0].error.as_deref(), Some("short"));
        assert_eq!(
            s.subs[0].options,
            GithubOptions {
                prs: false,
                issues: true,
                commits: true
            }
        );
        assert_eq!(s.subs[1].name, "foo");
        assert_eq!(s.subs[1].uid, None);
        assert_eq!(s.subs[2].name, "https://example.com/f");

        let empty = get_sns_settings(None);
        assert!(!empty.enabled);
        assert!(empty.subs.is_empty());
        assert!(empty.live_enabled && empty.uploads_enabled);
    }

    #[test]
    fn plan_poll_flow() {
        let item = |id: &str, published: &str| SnsItem {
            id: id.into(),
            published: Some(published.into()),
            ..Default::default()
        };
        let items = vec![
            item("3", "2026-01-03T00:00:00Z"),
            item("2", "2026-01-02T00:00:00Z"),
            item("1", "2026-01-01T00:00:00Z"),
        ];
        // 既読 1 を除き、古い順に送る
        let (send, seen) = plan_poll(&["1".into()], &items, "x", true, true);
        assert_eq!(
            send.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["2", "3"]
        );
        // 送信対象は seen に含めない（成功分は append_sent_seen で足す）
        assert_eq!(seen, ["1"]);
        assert_eq!(
            append_sent_seen(&seen, &["2".into(), "3".into()]),
            ["1", "2", "3"]
        );
        // 5件を超えた分は古い方から既読化し、最新5件だけ送る
        let many: Vec<SnsItem> = (1..=8)
            .map(|n| item(&n.to_string(), &format!("2026-01-0{n}T00:00:00Z")))
            .collect();
        let (send, seen) = plan_poll(&[], &many, "rss", true, true);
        assert_eq!(send.len(), SNS_MAX_SEND_PER_CYCLE);
        assert_eq!(send[0].id, "4");
        // 土台はあふれ分（1〜3）のみ。送信成功分を足すと全件既読になる。
        assert_eq!(seen, ["1", "2", "3"]);
        let sent_ids: Vec<String> = send.iter().map(|i| i.id.clone()).collect();
        assert_eq!(
            append_sent_seen(&seen, &sent_ids),
            ["1", "2", "3", "4", "5", "6", "7", "8"]
        );
        // YouTube: ライブ無効なら live は既読化して送らない
        let mut live_item = item("L", "2026-01-05T00:00:00Z");
        live_item.live = true;
        let (send, seen) = plan_poll(&[], &[live_item], "youtube", false, true);
        assert!(send.is_empty());
        assert_eq!(seen, ["L"]);
    }
}
