//! ニュース通知（GDELT DOC API / RSS・Atom）の取得結果パースと投稿整形の
//! 純粋ロジック。
//! 元: core/general/news/feeds.py / cog.py（format_post 等の整形部）
//!
//! 対象外: HTTP 取得（fetch_feed / fetch_custom_feed）、定期ポーリングと
//! 投稿（cog.py の poll_once）、設定パネル（Discord View）。
//!
//! Python 版との差分:
//! - 日時は datetime の代わりに Unix 秒（i64）で扱う。
//! - XML パースは外部クレートを使わず、RSS 2.0 / Atom の解釈に必要な
//!   範囲の最小パーサを同梱する（名前空間の URI 展開は ElementTree 相当）。
//! - RFC822 日時は email.utils.parsedate_to_datetime の代表的な形式
//!   （曜日任意・数値/名前ゾーン・2桁年）を再現する範囲に限る。
//! - parse_doc の title/url は Python の str() 変換を近似する
//!   （文字列以外のスカラーは十進表記、コンテナ型は空扱い）。

pub const API_URL: &str = "https://api.gdeltproject.org/api/v2/doc/doc";
pub const SITE_URL: &str = "https://www.gdeltproject.org/";
pub const USER_AGENT: &str = "AGOBOT news notifier (+https://agobot.app)";
pub const MAX_RECORDS: u32 = 25;
pub const TIMESPAN: &str = "24h";
/// cog.py の定期チェック定数。
pub const POLL_MINUTES: u32 = 15;
pub const MAX_POSTS_PER_POLL: usize = 5;
pub const FETCH_SPACING_SECONDS: u32 = 6;
pub const RATE_LIMIT_BACKOFF_SECONDS: u32 = 1800;
pub const CUSTOM_FETCH_SPACING_SECONDS: u32 = 2;
/// feeds.py: 1フィードから読む最新エントリ数。
pub const CUSTOM_FETCH_LIMIT: usize = 25;
pub const ATOM_NS: &str = "{http://www.w3.org/2005/Atom}";

/// キー → (表示名, DOC API のクエリ)。Python 版 TOPICS の並び順どおり。
pub static TOPICS: &[(&str, &str, &str)] = &[
    ("top", "日本のニュース", "sourcecountry:JA sourcelang:japanese"),
    ("politics", "政治", "(politics OR government OR election OR parliament OR diplomacy) sourcelang:japanese"),
    ("business", "経済", "(economy OR market OR stocks OR trade OR inflation) sourcelang:japanese"),
    ("world", "国際", "(summit OR \"foreign minister\" OR ukraine OR \"middle east\" OR nato OR \"un security council\") sourcelang:japanese"),
    ("sports", "スポーツ", "(baseball OR soccer OR olympics OR \"world cup\" OR tennis) sourcelang:japanese"),
    ("disaster", "防災", "(earthquake OR typhoon OR tsunami OR flood OR evacuation) sourcecountry:JA sourcelang:japanese"),
];

/// トピックの表示名（未知のキーは None。Python 版は KeyError）。
pub fn topic_label(key: &str) -> Option<&'static str> {
    TOPICS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, label, _)| *label)
}

fn topic_query(key: &str) -> Option<&'static str> {
    TOPICS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, q)| *q)
}

/// urllib.parse.urlencode（quote_plus）の再現:
/// 英数字と `_.-~` 以外を %XX 化し、空白は '+' にする。
fn quote_plus(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// feeds.build_url: トピックの DOC API URL（未知のキーは None）。
pub fn build_url(topic_key: &str) -> Option<String> {
    let query = topic_query(topic_key)?;
    let params = [
        ("query", query),
        ("mode", "ArtList"),
        ("format", "json"),
        ("maxrecords", "25"),
        ("sort", "datedesc"),
        ("timespan", TIMESPAN),
    ];
    let encoded: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k), quote_plus(v)))
        .collect();
    Some(format!("{API_URL}?{}", encoded.join("&")))
}

/// HTTP 429 の Retry-After ヘッダ解釈（feeds.fetch_feed の RateLimited 用）。
pub fn parse_retry_after(header: Option<&str>) -> Option<f64> {
    header.and_then(|h| h.trim().parse::<f64>().ok())
}

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ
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
            '"' => match self.parse_string()? {
                Json::Str(s) => Some(Json::Str(s)),
                _ => None,
            },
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
                                // サロゲートペア
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let cp = 0x10000
                                            + (((hi - 0xD800) as u32) << 10)
                                            + (lo as u32).wrapping_sub(0xDC00);
                                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi as u32).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)? as u16;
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
            if let Ok(n) = text.parse::<i64>() {
                return Some(Json::Int(n));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

// ---------------------------------------------------------------------
// 日時ヘルパ
// ---------------------------------------------------------------------

/// Howard Hinnant の days-from-civil（1970-01-01 = 0）。
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn days_in_month(year: i64, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][(month - 1) as usize]
}

fn valid_ymd(year: i64, month: u32, day: u32) -> bool {
    (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)
}

fn epoch_utc(year: i64, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> i64 {
    days_from_civil(year, month, day) * 86400 + hour as i64 * 3600 + min as i64 * 60 + sec as i64
}

// ---------------------------------------------------------------------
// GDELT DOC API のパース（feeds.py）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct NewsItem {
    pub feed_key: String, // TOPICS のキー（カスタムフィードは "custom"）
    pub title: String,
    pub link: String,
    pub published: Option<i64>, // Unix 秒（取れなければ None）
}

/// feeds._parse_seendate: "%Y%m%dT%H%M%SZ"（UTC）を Unix 秒にする。
pub fn parse_seendate(raw: &str) -> Option<i64> {
    let b: Vec<char> = raw.chars().collect();
    if b.len() != 16 || b[8] != 'T' || b[15] != 'Z' {
        return None;
    }
    let num = |from: usize, len: usize| -> Option<u32> {
        b[from..from + len].iter().collect::<String>().parse().ok()
    };
    let year = num(0, 4)? as i64;
    let (month, day) = (num(4, 2)?, num(6, 2)?);
    let (hour, min, sec) = (num(9, 2)?, num(11, 2)?, num(13, 2)?);
    if !valid_ymd(year, month, day) || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    Some(epoch_utc(year, month, day, hour, min, sec))
}

/// Python の `str(value or "")` の近似（スカラーのみ十進表記にする）。
fn py_str_or_empty(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => String::new(),
        Some(Json::Int(0)) => String::new(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::Num(n)) if *n == 0.0 => String::new(),
        Some(Json::Num(n)) => {
            if n.fract() == 0.0 && n.abs() < 1e16 {
                format!("{n:.1}")
            } else {
                format!("{n}")
            }
        }
        Some(Json::Str(s)) => s.clone(),
        Some(Json::Arr(items)) if items.is_empty() => String::new(),
        Some(Json::Obj(pairs)) if pairs.is_empty() => String::new(),
        Some(_) => String::new(),
    }
}

/// feeds.parse_doc: DOC API の JSON から記事を取り出す。
///
/// GDELT はエラー時に JSON でないテキストを返すことがあるため、
/// 壊れた応答では空リストを返す。
pub fn parse_doc(text: &str, topic_key: &str, limit: usize) -> Vec<NewsItem> {
    let data = match parse_json(text) {
        Some(d) => d,
        None => return Vec::new(),
    };
    let articles = match data.get("articles") {
        Some(Json::Arr(items)) => items,
        _ => return Vec::new(),
    };
    let mut items: Vec<NewsItem> = Vec::new();
    let mut seen_links: Vec<String> = Vec::new();
    for entry in articles {
        if !matches!(entry, Json::Obj(_)) {
            continue;
        }
        let title = py_str_or_empty(entry.get("title")).trim().to_string();
        let link = py_str_or_empty(entry.get("url")).trim().to_string();
        if title.is_empty() || link.is_empty() || seen_links.contains(&link) {
            continue;
        }
        seen_links.push(link.clone());
        let seendate = py_str_or_empty(entry.get("seendate"));
        items.push(NewsItem {
            feed_key: topic_key.to_string(),
            title,
            link,
            published: parse_seendate(&seendate),
        });
        if items.len() >= limit {
            break;
        }
    }
    items
}

/// feeds.select_new: 未投稿の記事を選ぶ。(投稿すべき記事（古い順）, 初回シードか)
///
/// seen が空（＝このサーバーの初回チェック）のときは、全件を「投稿済み」
/// として取り込むだけにする（bool が True）。新着が cap を超えたら
/// 新しい方を優先する。
pub fn select_new(items: &[NewsItem], seen_links: &[String], cap: usize) -> (Vec<NewsItem>, bool) {
    if seen_links.is_empty() {
        return (Vec::new(), true);
    }
    let mut fresh: Vec<NewsItem> = items
        .iter()
        .filter(|item| !seen_links.contains(&item.link))
        .cloned()
        .collect();
    // API は新しい順に返す前提で、投稿は古い順にする。
    fresh.reverse();
    if fresh.len() > cap {
        fresh = fresh[fresh.len() - cap..].to_vec();
    }
    (fresh, false)
}

// ---------------------------------------------------------------------
// RFC822 / ISO8601 日時（feeds.py の _parse_rfc822_date / _parse_iso_date）
// ---------------------------------------------------------------------

const MONTH_NAMES: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// email.utils の名前付きゾーン（UTC からのオフセット秒）。
fn named_zone_offset(name: &str) -> Option<i64> {
    match name {
        "UT" | "UTC" | "GMT" | "Z" => Some(0),
        "EST" => Some(-5 * 3600),
        "EDT" => Some(-4 * 3600),
        "CST" => Some(-6 * 3600),
        "CDT" => Some(-5 * 3600),
        "MST" => Some(-7 * 3600),
        "MDT" => Some(-6 * 3600),
        "PST" => Some(-8 * 3600),
        "PDT" => Some(-7 * 3600),
        _ => None,
    }
}

/// feeds._parse_rfc822_date: RFC822 日時を Unix 秒にする。
/// ゾーンが解釈できない場合は UTC 扱い（Python 版は naive を UTC に寄せる）。
pub fn parse_rfc822_date(raw: &str) -> Option<i64> {
    let tokens: Vec<String> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect();
    // 月名トークンを探す
    let month_idx = tokens
        .iter()
        .position(|t| MONTH_NAMES.contains(&t.trim_end_matches('.').to_lowercase().as_str()))?;
    let month = MONTH_NAMES
        .iter()
        .position(|m| *m == tokens[month_idx].trim_end_matches('.').to_lowercase())
        .unwrap() as u32
        + 1;
    // 日は月名の直前の数値、年は月名の直後の数値
    let day: u32 = tokens[..month_idx]
        .iter()
        .rev()
        .find_map(|t| t.parse::<u32>().ok())?;
    let mut year: i64 = tokens[month_idx + 1..]
        .iter()
        .find_map(|t| t.parse::<i64>().ok())?;
    if year < 50 {
        year += 2000;
    } else if year < 100 {
        year += 1900;
    }
    // 時刻トークン（':' を含む最初のもの）
    let time_idx = tokens[month_idx + 1..]
        .iter()
        .position(|t| t.contains(':'))
        .map(|i| i + month_idx + 1)?;
    let tparts: Vec<&str> = tokens[time_idx].split(':').collect();
    if tparts.len() < 2 || tparts.len() > 3 {
        return None;
    }
    let hour: u32 = tparts[0].parse().ok()?;
    let min: u32 = tparts[1].parse().ok()?;
    let sec: u32 = if tparts.len() == 3 {
        tparts[2].parse().ok()?
    } else {
        0
    };
    if !valid_ymd(year, month, day) || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    // ゾーンは時刻の直後のトークン
    let mut offset: i64 = 0;
    if let Some(zone) = tokens.get(time_idx + 1) {
        let z = zone.as_str();
        if (z.starts_with('+') || z.starts_with('-')) && z.len() == 5 {
            if let (Ok(zh), Ok(zm)) = (z[1..3].parse::<i64>(), z[3..5].parse::<i64>()) {
                offset = (zh * 3600 + zm * 60) * if z.starts_with('-') { -1 } else { 1 };
            }
        } else if let Some(named) = named_zone_offset(&z.to_uppercase()) {
            offset = named;
        }
    }
    Some(epoch_utc(year, month, day, hour, min, sec) - offset)
}

/// ISO8601（fromisoformat の代表形式）を Unix 秒にする。naive は UTC。
fn parse_iso_datetime(text: &str) -> Option<i64> {
    let b: Vec<char> = text.chars().collect();
    if b.len() < 10 {
        return None;
    }
    let num = |from: usize, len: usize| -> Option<u32> {
        b[from..from + len].iter().collect::<String>().parse().ok()
    };
    if b[4] != '-' || b[7] != '-' {
        return None;
    }
    let year = num(0, 4)? as i64;
    let (month, day) = (num(5, 2)?, num(8, 2)?);
    if !valid_ymd(year, month, day) {
        return None;
    }
    let mut hour = 0u32;
    let mut min = 0u32;
    let mut sec = 0u32;
    let mut frac = 0.0f64;
    let mut offset: i64 = 0;
    if b.len() > 10 {
        // 区切りは任意の1文字（fromisoformat の仕様）
        let mut i = 11;
        hour = num(i, 2)?;
        i += 2;
        if i < b.len() && b[i] == ':' {
            min = num(i + 1, 2)?;
            i += 3;
            if i < b.len() && b[i] == ':' {
                sec = num(i + 1, 2)?;
                i += 3;
                if i < b.len() && (b[i] == '.' || b[i] == ',') {
                    let start = i + 1;
                    let mut j = start;
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    let digits: String = b[start..j].iter().collect();
                    if digits.is_empty() {
                        return None;
                    }
                    frac = format!("0.{digits}").parse().ok()?;
                    i = j;
                }
            }
        }
        if i < b.len() {
            match b[i] {
                'Z' => {
                    i += 1;
                }
                '+' | '-' => {
                    let sign: i64 = if b[i] == '-' { -1 } else { 1 };
                    let rest: String = b[i + 1..].iter().collect();
                    let digits: String = rest.chars().filter(|c| *c != ':').collect();
                    if digits.len() < 2 || !digits.chars().all(|c| c.is_ascii_digit()) {
                        return None;
                    }
                    let zh: i64 = digits[..2].parse().ok()?;
                    let zm: i64 = if digits.len() >= 4 {
                        digits[2..4].parse().ok()?
                    } else {
                        0
                    };
                    let zs: i64 = if digits.len() >= 6 {
                        digits[4..6].parse().ok()?
                    } else {
                        0
                    };
                    offset = sign * (zh * 3600 + zm * 60 + zs);
                    i = b.len();
                }
                _ => return None,
            }
        }
        if i != b.len() {
            return None;
        }
    }
    if hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    let base = epoch_utc(year, month, day, hour, min, sec) - offset;
    // Python の int(timestamp()) は 0 方向への切り捨て
    Some((base as f64 + frac) as i64)
}

/// feeds._parse_iso_date: ISO8601 を Unix 秒にする（失敗時は RFC822 で再試行）。
pub fn parse_iso_date(raw: &str) -> Option<i64> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let replaced;
    let text = if let Some(stripped) = text.strip_suffix('Z') {
        replaced = format!("{stripped}+00:00");
        &replaced
    } else {
        text
    };
    match parse_iso_datetime(text) {
        Some(epoch) => Some(epoch),
        None => parse_rfc822_date(raw),
    }
}

// ---------------------------------------------------------------------
// 最小 XML パーサ（ElementTree の RSS / Atom 解釈に必要な範囲）
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
struct XmlElem {
    name: String, // 名前空間 URI を展開したタグ名
    attrs: Vec<(String, String)>,
    text: String, // 最初の子要素より前のテキスト（ElementTree の .text）
    children: Vec<XmlElem>,
}

impl XmlElem {
    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn find(&self, tag: &str) -> Option<&XmlElem> {
        self.children.iter().find(|c| c.name == tag)
    }

    fn find_all(&self, tag: &str) -> Vec<&XmlElem> {
        self.children.iter().filter(|c| c.name == tag).collect()
    }
}

struct XmlParser {
    chars: Vec<char>,
    pos: usize,
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                char::from_u32(u32::from_str_radix(hex, 16).ok()?)
            } else if let Some(dec) = entity.strip_prefix('#') {
                char::from_u32(dec.parse().ok()?)
            } else {
                None
            }
        }
    }
}

fn decode_entities(text: &str) -> Option<String> {
    if !text.contains('&') {
        return Some(text.to_string());
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('&') {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 1..];
        let semi = after.find(';')?;
        out.push(decode_entity(&after[..semi])?);
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Some(out)
}

impl XmlParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.pos + i) == Some(&c))
    }

    fn skip_until(&mut self, marker: &str) -> Option<()> {
        let m: Vec<char> = marker.chars().collect();
        while self.pos + m.len() <= self.chars.len() {
            if self.chars[self.pos..self.pos + m.len()] == m[..] {
                self.pos += m.len();
                return Some(());
            }
            self.pos += 1;
        }
        None
    }

    /// 宣言・コメント・DOCTYPE を読み飛ばす。
    fn skip_misc(&mut self) -> Option<()> {
        loop {
            while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
                self.pos += 1;
            }
            if self.starts_with("<?") {
                self.pos += 2;
                self.skip_until("?>")?;
            } else if self.starts_with("<!--") {
                self.pos += 4;
                self.skip_until("-->")?;
            } else if self.starts_with("<!DOCTYPE") {
                // 内部サブセット [ ... ] 内の '>' を避けて読み飛ばす
                let mut depth = 0i32;
                while let Some(c) = self.peek() {
                    self.pos += 1;
                    match c {
                        '[' => depth += 1,
                        ']' => depth -= 1,
                        '>' if depth <= 0 => break,
                        _ => {}
                    }
                }
            } else {
                return Some(());
            }
        }
    }

    fn read_name(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_whitespace() || c == '/' || c == '>' || c == '=' || c == '?' {
                break;
            }
            self.pos += 1;
        }
        self.chars[start..self.pos].iter().collect()
    }

    fn expand_name(&self, raw: &str, ns_stack: &[(String, String)]) -> String {
        if let Some((prefix, local)) = raw.split_once(':') {
            for (p, uri) in ns_stack.iter().rev() {
                if p == prefix {
                    return format!("{{{uri}}}{local}");
                }
            }
            raw.to_string()
        } else {
            for (p, uri) in ns_stack.iter().rev() {
                if p.is_empty() {
                    if !uri.is_empty() {
                        return format!("{{{uri}}}{raw}");
                    }
                    break;
                }
            }
            raw.to_string()
        }
    }

    fn parse_element(&mut self, ns_stack: &mut Vec<(String, String)>) -> Option<XmlElem> {
        if self.peek() != Some('<') {
            return None;
        }
        self.pos += 1;
        let raw_name = self.read_name();
        if raw_name.is_empty() {
            return None;
        }
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut self_closing = false;
        loop {
            while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
                self.pos += 1;
            }
            match self.peek()? {
                '/' => {
                    self.pos += 1;
                    if self.peek() != Some('>') {
                        return None;
                    }
                    self.pos += 1;
                    self_closing = true;
                    break;
                }
                '>' => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    let attr_name = self.read_name();
                    if attr_name.is_empty() {
                        return None;
                    }
                    while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
                        self.pos += 1;
                    }
                    if self.peek() != Some('=') {
                        return None;
                    }
                    self.pos += 1;
                    while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
                        self.pos += 1;
                    }
                    let quote = self.peek()?;
                    if quote != '"' && quote != '\'' {
                        return None;
                    }
                    self.pos += 1;
                    let start = self.pos;
                    while self.peek() != Some(quote) {
                        self.peek()?;
                        self.pos += 1;
                    }
                    let raw_value: String = self.chars[start..self.pos].iter().collect();
                    self.pos += 1;
                    attrs.push((attr_name, decode_entities(&raw_value)?));
                }
            }
        }
        // この要素で宣言された名前空間を積む
        let ns_mark = ns_stack.len();
        for (k, v) in &attrs {
            if k == "xmlns" {
                ns_stack.push((String::new(), v.clone()));
            } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                ns_stack.push((prefix.to_string(), v.clone()));
            }
        }
        let name = self.expand_name(&raw_name, ns_stack);
        let mut elem = XmlElem {
            name,
            attrs,
            text: String::new(),
            children: Vec::new(),
        };
        if self_closing {
            ns_stack.truncate(ns_mark);
            return Some(elem);
        }
        let mut seen_child = false;
        loop {
            if self.pos >= self.chars.len() {
                return None;
            }
            if self.starts_with("</") {
                self.pos += 2;
                let end_name = self.read_name();
                while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
                    self.pos += 1;
                }
                if self.peek() != Some('>') || end_name != raw_name {
                    return None;
                }
                self.pos += 1;
                break;
            } else if self.starts_with("<!--") {
                self.pos += 4;
                self.skip_until("-->")?;
            } else if self.starts_with("<![CDATA[") {
                self.pos += 9;
                let start = self.pos;
                self.skip_until("]]>")?;
                if !seen_child {
                    let text: String = self.chars[start..self.pos - 3].iter().collect();
                    elem.text.push_str(&text);
                }
            } else if self.starts_with("<?") {
                self.pos += 2;
                self.skip_until("?>")?;
            } else if self.peek() == Some('<') {
                let child = self.parse_element(ns_stack)?;
                elem.children.push(child);
                seen_child = true;
            } else {
                let start = self.pos;
                while self.peek() != Some('<') && self.peek().is_some() {
                    self.pos += 1;
                }
                if !seen_child {
                    let raw_text: String = self.chars[start..self.pos].iter().collect();
                    elem.text.push_str(&decode_entities(&raw_text)?);
                }
            }
        }
        ns_stack.truncate(ns_mark);
        Some(elem)
    }
}

fn parse_xml(text: &str) -> Option<XmlElem> {
    let mut parser = XmlParser {
        chars: text.chars().filter(|c| *c != '\u{FEFF}').collect(),
        pos: 0,
    };
    parser.skip_misc()?;
    let mut ns_stack = Vec::new();
    let root = parser.parse_element(&mut ns_stack)?;
    parser.skip_misc()?;
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(root)
}

/// feeds._child_text: 子要素のテキスト（無ければ空、両端の空白は除く）。
fn child_text(elem: &XmlElem, tag: &str) -> String {
    match elem.find(tag) {
        Some(child) => child.text.trim().to_string(),
        None => String::new(),
    }
}

/// feeds.parse_feed_xml: RSS 2.0 / Atom の XML を NewsItem のリストにする。
///
/// 解釈できない・項目が無い場合は空リスト。タイトルかリンクが無い
/// エントリは落とす（リンクは guid で代替できる場合のみ使う）。
pub fn parse_feed_xml(text: &str, limit: usize) -> Vec<NewsItem> {
    let root = match parse_xml(text) {
        Some(r) => r,
        None => return Vec::new(),
    };
    let mut items: Vec<NewsItem> = Vec::new();
    if root.name.ends_with("}feed") || root.name == "feed" {
        let entry_tag = format!("{ATOM_NS}entry");
        let title_tag = format!("{ATOM_NS}title");
        let link_tag = format!("{ATOM_NS}link");
        let published_tag = format!("{ATOM_NS}published");
        let updated_tag = format!("{ATOM_NS}updated");
        for entry in root.find_all(&entry_tag) {
            let title = child_text(entry, &title_tag);
            let mut link = String::new();
            for link_elem in entry.find_all(&link_tag) {
                let rel = link_elem.attr("rel").unwrap_or("alternate");
                if rel == "alternate" {
                    if let Some(href) = link_elem.attr("href") {
                        if !href.is_empty() {
                            link = href.trim().to_string();
                            break;
                        }
                    }
                }
            }
            if link.is_empty() {
                if let Some(first) = entry.find(&link_tag) {
                    link = first.attr("href").unwrap_or("").trim().to_string();
                }
            }
            let published_raw = {
                let p = child_text(entry, &published_tag);
                if !p.is_empty() {
                    p
                } else {
                    child_text(entry, &updated_tag)
                }
            };
            if !title.is_empty() && !link.is_empty() {
                items.push(NewsItem {
                    feed_key: "custom".to_string(),
                    title,
                    link,
                    published: parse_iso_date(&published_raw),
                });
            }
            if items.len() >= limit {
                break;
            }
        }
        return items;
    }
    let channel = match root.find("channel") {
        Some(c) => c,
        None => return Vec::new(),
    };
    for entry in channel.find_all("item") {
        let title = child_text(entry, "title");
        let mut link = child_text(entry, "link");
        if link.is_empty() {
            if let Some(guid) = entry.find("guid") {
                if guid.attr("isPermaLink") != Some("false") {
                    link = guid.text.trim().to_string();
                }
            }
        }
        let published_raw = child_text(entry, "pubDate");
        if !title.is_empty() && !link.is_empty() {
            items.push(NewsItem {
                feed_key: "custom".to_string(),
                title,
                link,
                published: parse_rfc822_date(&published_raw),
            });
        }
        if items.len() >= limit {
            break;
        }
    }
    // 日時が分かるものは新しい順に並べ替える（日時不明は末尾に元の順序で）
    let mut dated: Vec<NewsItem> = items
        .iter()
        .filter(|i| i.published.is_some())
        .cloned()
        .collect();
    let undated: Vec<NewsItem> = items
        .iter()
        .filter(|i| i.published.is_none())
        .cloned()
        .collect();
    dated.sort_by_key(|item| std::cmp::Reverse(item.published));
    dated.extend(undated);
    dated
}

// ---------------------------------------------------------------------
// 投稿整形（cog.py）
// ---------------------------------------------------------------------

/// JST の HH:MM 表記（cog の `{published.astimezone(JST):%H:%M}`）。
fn jst_hhmm(epoch: i64) -> String {
    let secs = (epoch + 9 * 3600).rem_euclid(86400);
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

fn post_lines(items: &[NewsItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| {
            let title = item.title.replace('[', "［").replace(']', "］");
            let when = match item.published {
                Some(p) => format!("（{}）", jst_hhmm(p)),
                None => String::new(),
            };
            format!("・[{title}]({}){when}", item.link)
        })
        .collect()
}

/// cog.format_post: 新着記事を1メッセージ分のテキストに整形する。
/// 末尾の出典表記は GDELT の利用条件（出典明記＋リンク）。
pub fn format_post(items: &[NewsItem], topic_keys: &[&str]) -> String {
    let labels: Vec<&str> = topic_keys
        .iter()
        .filter_map(|key| topic_label(key))
        .collect();
    let mut lines = vec![format!("📰 **ニュース（{}）**", labels.join("・"))];
    lines.extend(post_lines(items));
    lines.push(format!("-# データ: [GDELT Project]({SITE_URL})"));
    lines.join("\n")
}

/// cog.format_custom_post: カスタムフィードの新着を1メッセージ分に整形する。
pub fn format_custom_post(items: &[NewsItem], feed_name: &str) -> String {
    let name = feed_name.replace('[', "［").replace(']', "］");
    let mut lines = vec![format!("📡 **{name}**")];
    lines.extend(post_lines(items));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_url_oracle() {
        // Python 原本（feeds.build_url）の実行結果
        assert_eq!(
            build_url("top").unwrap(),
            "https://api.gdeltproject.org/api/v2/doc/doc?query=sourcecountry%3AJA+sourcelang%3Ajapanese&mode=ArtList&format=json&maxrecords=25&sort=datedesc&timespan=24h"
        );
        assert_eq!(
            build_url("politics").unwrap(),
            "https://api.gdeltproject.org/api/v2/doc/doc?query=%28politics+OR+government+OR+election+OR+parliament+OR+diplomacy%29+sourcelang%3Ajapanese&mode=ArtList&format=json&maxrecords=25&sort=datedesc&timespan=24h"
        );
        assert_eq!(
            build_url("world").unwrap(),
            "https://api.gdeltproject.org/api/v2/doc/doc?query=%28summit+OR+%22foreign+minister%22+OR+ukraine+OR+%22middle+east%22+OR+nato+OR+%22un+security+council%22%29+sourcelang%3Ajapanese&mode=ArtList&format=json&maxrecords=25&sort=datedesc&timespan=24h"
        );
        assert_eq!(
            build_url("disaster").unwrap(),
            "https://api.gdeltproject.org/api/v2/doc/doc?query=%28earthquake+OR+typhoon+OR+tsunami+OR+flood+OR+evacuation%29+sourcecountry%3AJA+sourcelang%3Ajapanese&mode=ArtList&format=json&maxrecords=25&sort=datedesc&timespan=24h"
        );
        assert_eq!(build_url("unknown"), None);
        assert_eq!(topic_label("sports"), Some("スポーツ"));
        assert_eq!(parse_retry_after(Some("30")), Some(30.0));
        assert_eq!(parse_retry_after(Some("abc")), None);
        assert_eq!(parse_retry_after(None), None);
    }

    const DOC_JSON: &str = r#"{"articles": [
        {"title": "  記事A  ", "url": "https://example.com/a", "seendate": "20261110T030000Z"},
        {"title": "記事B", "url": "https://example.com/a", "seendate": "20261110T040000Z"},
        {"title": "", "url": "https://example.com/c", "seendate": "20261110T050000Z"},
        {"title": "記事D", "url": "", "seendate": "20261110T060000Z"},
        {"title": "記事E", "url": "https://example.com/e", "seendate": "bad"},
        {"title": "記事F", "url": "https://example.com/f"},
        "not-a-dict",
        {"title": "記事G", "url": "https://example.com/g", "seendate": "20261109T230000Z"}
    ]}"#;

    #[test]
    fn parse_doc_oracle() {
        let items = parse_doc(DOC_JSON, "top", 20);
        // Python 原本の実行結果（重複リンク・空タイトル・空リンクは除外）
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].title, "記事A");
        assert_eq!(items[0].published, Some(1794279600));
        assert_eq!(items[1].title, "記事E");
        assert_eq!(items[1].published, None);
        assert_eq!(items[2].title, "記事F");
        assert_eq!(items[3].title, "記事G");
        assert_eq!(items[3].published, Some(1794265200));
        assert_eq!(parse_doc(DOC_JSON, "top", 2).len(), 2);
        assert!(parse_doc("not json", "top", 20).is_empty());
        assert!(parse_doc(r#"{"x": 1}"#, "top", 20).is_empty());
        assert_eq!(parse_seendate("20261110T030000Z"), Some(1794279600));
        assert_eq!(parse_seendate("20261340T030000Z"), None);
        assert_eq!(parse_seendate(""), None);
    }

    fn ni(link: &str) -> NewsItem {
        NewsItem {
            feed_key: "top".to_string(),
            title: link.to_string(),
            link: link.to_string(),
            published: None,
        }
    }

    #[test]
    fn select_new_oracle() {
        let items: Vec<NewsItem> = (1..=5)
            .rev()
            .map(|n| ni(&format!("https://e/{n}")))
            .collect();
        let (fresh, seeded) = select_new(&items, &[], 5);
        assert!(fresh.is_empty() && seeded);
        let (fresh, seeded) = select_new(&items, &["https://e/3".to_string()], 5);
        assert!(!seeded);
        assert_eq!(
            fresh.iter().map(|i| i.link.as_str()).collect::<Vec<_>>(),
            vec!["https://e/1", "https://e/2", "https://e/4", "https://e/5"]
        );
        let (fresh, _) = select_new(&items, &["https://e/99".to_string()], 2);
        assert_eq!(
            fresh.iter().map(|i| i.link.as_str()).collect::<Vec<_>>(),
            vec!["https://e/4", "https://e/5"]
        );
        let all_seen: Vec<String> = (1..=5).map(|n| format!("https://e/{n}")).collect();
        let (fresh, seeded) = select_new(&items, &all_seen, 5);
        assert!(fresh.is_empty() && !seeded);
    }

    #[test]
    fn rfc822_and_iso_oracle() {
        // Python 原本（email.utils.parsedate_to_datetime 経由）の実行結果
        assert_eq!(
            parse_rfc822_date("Mon, 10 Nov 2025 03:00:00 GMT"),
            Some(1762743600)
        );
        assert_eq!(
            parse_rfc822_date("10 Nov 2025 03:00:00 -0500"),
            Some(1762761600)
        );
        assert_eq!(
            parse_rfc822_date("Mon, 10 Nov 2025 03:00:00 EST"),
            Some(1762761600)
        );
        assert_eq!(
            parse_rfc822_date("Mon, 10 Nov 2025 03:00:00"),
            Some(1762743600)
        );
        assert_eq!(parse_rfc822_date("garbage"), None);
        assert_eq!(parse_rfc822_date(""), None);
        assert_eq!(parse_iso_date("2025-11-10T03:00:00Z"), Some(1762743600));
        assert_eq!(parse_iso_date("2025-11-10T03:00:00"), Some(1762743600));
        assert_eq!(parse_iso_date("2025-11-10"), Some(1762732800));
        assert_eq!(
            parse_iso_date("Mon, 10 Nov 2025 03:00:00 GMT"),
            Some(1762743600)
        );
        assert_eq!(parse_iso_date(""), None);
        assert_eq!(parse_iso_date("garbage"), None);
    }

    const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>Test</title>
<item><title>古い記事</title><link>https://example.com/old</link><pubDate>Mon, 10 Nov 2025 03:00:00 GMT</pubDate></item>
<item><title>新しい記事</title><link>https://example.com/new</link><pubDate>Tue, 11 Nov 2025 03:00:00 +0900</pubDate></item>
<item><title>日時なし</title><link>https://example.com/nodate</link></item>
<item><title>GUID代替</title><guid isPermaLink="true">https://example.com/guid</guid><pubDate>Wed, 12 Nov 2025 03:00:00 GMT</pubDate></item>
<item><title>GUID非リンク</title><guid isPermaLink="false">abc123</guid></item>
<item><title>リンクなし</title></item>
<item><title><![CDATA[CDATA & タイトル]]></title><link>https://example.com/cdata</link><pubDate>Thu, 13 Nov 2025 12:00:00 GMT</pubDate></item>
</channel></rss>"#;

    #[test]
    fn parse_feed_xml_rss_oracle() {
        let items = parse_feed_xml(RSS, CUSTOM_FETCH_LIMIT);
        // Python 原本の実行結果（日時降順・日時なしは末尾、guid 代替あり）
        let got: Vec<(&str, Option<i64>)> = items
            .iter()
            .map(|i| (i.title.as_str(), i.published))
            .collect();
        assert_eq!(
            got,
            vec![
                ("CDATA & タイトル", Some(1763035200)),
                ("GUID代替", Some(1762916400)),
                ("新しい記事", Some(1762797600)),
                ("古い記事", Some(1762743600)),
                ("日時なし", None),
            ]
        );
        assert!(items.iter().all(|i| i.feed_key == "custom"));
        assert!(parse_feed_xml("<rss><channel>", CUSTOM_FETCH_LIMIT).is_empty());
        assert!(parse_feed_xml("<html></html>", CUSTOM_FETCH_LIMIT).is_empty());
        assert_eq!(parse_feed_xml(RSS, 2).len(), 2);
    }

    const ATOM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<entry><title>Atom記事1</title><link rel="self" href="https://example.com/self"/><link rel="alternate" href="https://example.com/a1"/><published>2025-11-10T03:00:00Z</published></entry>
<entry><title>Atom記事2</title><link href="https://example.com/a2"/><updated>2025-11-11T03:00:00+09:00</updated></entry>
<entry><title>リンクなしAtom</title></entry>
</feed>"#;

    #[test]
    fn parse_feed_xml_atom_oracle() {
        let items = parse_feed_xml(ATOM, CUSTOM_FETCH_LIMIT);
        // Python 原本の実行結果（rel=alternate 優先・フィード順のまま）
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Atom記事1");
        assert_eq!(items[0].link, "https://example.com/a1");
        assert_eq!(items[0].published, Some(1762743600));
        assert_eq!(items[1].title, "Atom記事2");
        assert_eq!(items[1].link, "https://example.com/a2");
        assert_eq!(items[1].published, Some(1762797600));
    }

    #[test]
    fn format_post_oracle() {
        let items = vec![
            NewsItem {
                feed_key: "top".into(),
                title: "タイトル[改]".into(),
                link: "https://e/1".into(),
                published: Some(1762743600),
            },
            NewsItem {
                feed_key: "top".into(),
                title: "時刻なし".into(),
                link: "https://e/2".into(),
                published: None,
            },
        ];
        // Python 原本の実行結果（JST 12:00 表記・角括弧の全角化・出典行）
        assert_eq!(
            format_post(&items, &["top", "sports", "unknownkey"]),
            "📰 **ニュース（日本のニュース・スポーツ）**\n・[タイトル［改］](https://e/1)（12:00）\n・[時刻なし](https://e/2)\n-# データ: [GDELT Project](https://www.gdeltproject.org/)"
        );
        assert_eq!(
            format_custom_post(&items, "公式[ブログ]"),
            "📡 **公式［ブログ］**\n・[タイトル［改］](https://e/1)（12:00）\n・[時刻なし](https://e/2)"
        );
    }
}
