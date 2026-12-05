//! Discord Quest 通知のフィード解釈・言語圏判定・設定検証・巡回計画の
//! 純粋ロジック。
//! 元: core/support/quest.py（QuestFetcher の遅延計算・_quest_poll_guild の
//! 既読/新着計算を含む）
//!
//! 対象外: HTTP 取得（QuestFetcher.fetch の通信部）、Discord への送信と
//! 設定パネル（QuestNotifyPanel 等の View）、ギルド言語の取得経路
//! （quest_guild_language はストア/配線側。言語コード→国集合の変換は移植）。
//! parse_quest_feed の RSS 2.0 フォールバックは sns 側の
//! parse_rss_feed（core/support/sns.py と同じ）を共用する。
//!
//! Python 版との差分:
//! - 日時は文字列（ends_at）のまま保持し、epoch 変換（sns_epoch）は
//!   配線側の責務として plan_poll では PollItem.ends_epoch で受ける。
//! - JSON パーサのエラーメッセージ文言は Python の json モジュールと
//!   異なる（QuestError の接頭辞と意味は同一）。
//! - parse_quest_regions の戻り値は BTreeMap（Python 版 dict の挿入順は
//!   保持しない。利用側は ID 引きのみ）。
//! - Python の str() 変換はスカラーのみ再現する（コンテナ型は空扱い）。

use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

pub const QUEST_SECTION: &str = "quest_notify";
pub const QUEST_MAX_SEEN: usize = 2000;
pub const QUEST_MAX_SEND_PER_CYCLE: usize = 5;
pub const QUEST_MAX_BODY: usize = 16 * 1024 * 1024;
pub const QUEST_POLL_SECONDS: u32 = 900;
pub const QUEST_USER_AGENT: &str = "SupportBot-QuestNotifier/1.0";
pub const QUEST_FEED_URL: &str = "https://api.discordquest.com/api/quests";
pub const QUEST_REGIONS_URL: &str = "https://api.discordquest.com/api/regions";
/// 言語設定を探すセクション/キー（quest_guild_language の探索順）。
pub const QUEST_LANG_SECTIONS: [&str; 4] = ["language", "localization", "locale", "lang"];
pub const QUEST_LANG_KEYS: [&str; 5] = ["language", "locale", "lang", "code", "value"];

/// 管理者にそのまま見せてよい取得・設定エラー。
#[derive(Debug, Clone, PartialEq)]
pub struct QuestError(pub String);

impl std::fmt::Display for QuestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for QuestError {}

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
// Python の値変換ヘルパ
// ---------------------------------------------------------------------

/// Python の float 表記（str(2.0) = "2.0"）の近似。
fn py_float_str(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e16 {
        format!("{n:.1}")
    } else {
        format!("{n}")
    }
}

/// 真値のスカラーに対する Python の str()（コンテナ型は空扱い）。
fn py_str_of_truthy(value: &Json) -> String {
    match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => py_float_str(*n),
        Json::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        _ => String::new(),
    }
}

/// Python の `str(value or "")`。
fn py_str_or_empty(value: Option<&Json>) -> String {
    match value {
        Some(v) if v.truthy() => py_str_of_truthy(v),
        _ => String::new(),
    }
}

/// Python の数値等価（True == 1 等、bool も数値として比べる）。
fn py_num_eq(value: Option<&Json>, target: f64) -> bool {
    match value {
        Some(Json::Int(n)) => *n as f64 == target,
        Some(Json::Num(n)) => *n == target,
        Some(Json::Bool(b)) => *b as i64 as f64 == target,
        _ => false,
    }
}

/// 文字列を先頭 `n` 文字に切り詰める（Python の [:n]）。
fn take_chars(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// 整数をカンマ区切りにする（Python の f"{n:,}"）。
fn group_thousands(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// ID の検証（str / int で bool でなく、空白でないこと）。
/// 戻り値は strip 済みの文字列（切り詰めは呼び出し側）。
fn validate_id(value: Option<&Json>) -> Option<String> {
    let text = match value {
        Some(Json::Str(s)) => s.clone(),
        Some(Json::Int(n)) => n.to_string(),
        _ => return None,
    };
    let stripped = text.trim();
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

// ---------------------------------------------------------------------
// 言語 → 国コード集合（QUEST_LANGUAGE_COUNTRIES）
// ---------------------------------------------------------------------

/// ギルドの言語 → 通知対象にする国・地域（ISO 3166-1 alpha-2）。
pub static QUEST_LANGUAGE_COUNTRIES: &[(&str, &[&str])] = &[
    ("ja", &["JP"]),
    ("ko", &["KR"]),
    ("zh", &["CN", "TW", "HK"]),
    ("zh-cn", &["CN"]),
    ("zh-tw", &["TW", "HK"]),
    ("en", &["US", "GB", "CA", "AU", "NZ", "IE"]),
    ("en-us", &["US"]),
    ("en-gb", &["GB"]),
    ("fr", &["FR", "BE", "CH", "CA"]),
    ("de", &["DE", "AT", "CH"]),
    ("it", &["IT"]),
    ("nl", &["NL"]),
    ("es", &["ES", "MX", "AR", "CL", "CO"]),
    ("es-es", &["ES"]),
    ("es-419", &["MX", "AR", "CL", "CO"]),
    ("pt", &["BR", "PT"]),
    ("pt-br", &["BR"]),
    ("ru", &["RU"]),
    ("uk", &["UA"]),
    ("pl", &["PL"]),
    ("tr", &["TR"]),
    ("id", &["ID"]),
    ("th", &["TH"]),
    ("vi", &["VN"]),
    ("hi", &["IN"]),
    ("sv", &["SE"]),
    ("sv-se", &["SE"]),
    ("da", &["DK"]),
    ("fi", &["FI"]),
    ("no", &["NO"]),
    ("cs", &["CZ"]),
    ("hu", &["HU"]),
    ("el", &["GR"]),
    ("ro", &["RO"]),
    ("bg", &["BG"]),
    ("hr", &["HR"]),
    ("lt", &["LT"]),
    ("ar", &["SA", "AE", "EG"]),
];

/// 言語コードの形（Python 版 _QUEST_LANG_RE の fullmatch）:
/// 英字2〜3文字＋任意の「-英数2〜4文字」。
fn valid_lang_code(code: &str) -> bool {
    let mut parts = code.splitn(2, '-');
    let head = parts.next().unwrap_or("");
    if head.len() < 2 || head.len() > 3 || !head.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(tail) => {
            tail.len() >= 2 && tail.len() <= 4 && tail.chars().all(|c| c.is_ascii_alphanumeric())
        }
    }
}

/// 言語コード（ja / en-US / zh_TW など）を国コード集合にする。不明なら空集合。
pub fn quest_language_countries(language: Option<&str>) -> BTreeSet<String> {
    let code = language
        .unwrap_or("")
        .trim()
        .to_lowercase()
        .replace('_', "-");
    if !valid_lang_code(&code) {
        return BTreeSet::new();
    }
    let lookup = |key: &str| {
        QUEST_LANGUAGE_COUNTRIES
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, countries)| {
                countries
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<BTreeSet<_>>()
            })
    };
    if let Some(set) = lookup(&code) {
        return set;
    }
    let head = code.split('-').next().unwrap_or("");
    lookup(head).unwrap_or_default()
}

// ---------------------------------------------------------------------
// リージョン（提供国）情報
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuestRegion {
    pub include: BTreeSet<String>,
    pub exclude: BTreeSet<String>,
    pub is_global: bool,
}

impl QuestRegion {
    /// countries のいずれかで提供されるか。提供範囲が不明なQuestは除外しない。
    pub fn available_in(&self, countries: &BTreeSet<String>) -> bool {
        if self.include.is_empty() && self.exclude.is_empty() && !self.is_global {
            return true;
        }
        countries.iter().any(|c| {
            !self.exclude.contains(c) && (self.include.is_empty() || self.include.contains(c))
        })
    }
}

/// _quest_country: 国コードの正規化（UK は GB に寄せる）。
fn quest_country(value: Option<&Json>) -> Option<String> {
    let text = match value {
        Some(Json::Str(s)) => s,
        _ => return None,
    };
    if text.trim().is_empty() {
        return None;
    }
    let code = text.trim().to_uppercase();
    Some(if code == "UK" { "GB".to_string() } else { code })
}

fn country_set(value: Option<&Json>) -> BTreeSet<String> {
    match value {
        Some(Json::Arr(items)) => items
            .iter()
            .filter_map(|v| quest_country(Some(v)))
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn strip_bom(data: &[u8]) -> &[u8] {
    data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)
}

/// parse_quest_regions: /api/regions を {quest_id: QuestRegion} にする。
pub fn parse_quest_regions(data: &[u8]) -> Result<BTreeMap<String, QuestRegion>, QuestError> {
    let data = strip_bom(data);
    let text = std::str::from_utf8(data).map_err(|e| {
        QuestError(format!(
            "リージョン情報のJSONを解析できませんでした（{e}）。"
        ))
    })?;
    let payload = parse_json(text).ok_or_else(|| {
        QuestError(
            "リージョン情報のJSONを解析できませんでした（JSONの構文を解釈できませんでした）。"
                .to_string(),
        )
    })?;
    let rows: &[Json] = match &payload {
        Json::Obj(_) => match payload.get("quests") {
            Some(Json::Arr(rows)) => rows,
            _ => {
                return Err(QuestError(
                    "リージョン情報の形式を認識できませんでした。".to_string(),
                ))
            }
        },
        Json::Arr(rows) => rows,
        _ => {
            return Err(QuestError(
                "リージョン情報の形式を認識できませんでした。".to_string(),
            ))
        }
    };
    // rows は payload 内への借用だと後段と競合するため所有権を取る
    let rows: Vec<Json> = rows.to_vec();
    let mut result: BTreeMap<String, QuestRegion> = BTreeMap::new();
    for row in &rows {
        if !matches!(row, Json::Obj(_)) {
            continue;
        }
        let raw_id = validate_id(row.get("id"));
        let raw_id = match raw_id {
            Some(id) => id,
            None => continue,
        };
        let (include_raw, exclude_raw): (Option<&Json>, Option<&Json>) = match row.get("regions") {
            Some(arr @ Json::Arr(_)) => (Some(arr), None),
            Some(obj @ Json::Obj(_)) => (
                obj.get("include").filter(|v| v.truthy()),
                obj.get("exclude").filter(|v| v.truthy()),
            ),
            _ => (None, None),
        };
        result.insert(
            take_chars(&raw_id, 100),
            QuestRegion {
                include: country_set(include_raw),
                exclude: country_set(exclude_raw),
                is_global: matches!(row.get("is_global"), Some(Json::Bool(true))),
            },
        );
    }
    Ok(result)
}

// ---------------------------------------------------------------------
// URL 検証
// ---------------------------------------------------------------------

/// URL のスキームが http/https か（urlparse の scheme 判定の近似）。
fn has_http_scheme(value: &str) -> bool {
    let colon = match value.find(':') {
        Some(i) => i,
        None => return false,
    };
    let scheme = &value[..colon];
    if scheme.is_empty()
        || !scheme.chars().next().unwrap().is_ascii_alphabetic()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return false;
    }
    // ':' より前に '/', '?', '#' がある場合はスキームではない
    if value[..colon].contains(['/', '?', '#']) {
        return false;
    }
    let lower = scheme.to_lowercase();
    lower == "http" || lower == "https"
}

/// _quest_http_url: http/https の URL だけを通し、500文字に切り詰める。
pub fn quest_http_url(value: Option<&Json>) -> Option<String> {
    let text = match value {
        Some(Json::Str(s)) => s,
        _ => return None,
    };
    let trimmed = text.trim();
    if has_http_scheme(trimmed) {
        Some(take_chars(trimmed, 500))
    } else {
        None
    }
}

/// _quest_feed_url: フィード URL（不正なら空文字）。
pub fn quest_feed_url() -> String {
    if has_http_scheme(QUEST_FEED_URL) {
        QUEST_FEED_URL.to_string()
    } else {
        String::new()
    }
}

// ---------------------------------------------------------------------
// QuestItem とフィード解釈
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuestItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub reward: String,
    pub reward_type: String,
    pub game: String,
    pub ends_at: Option<String>,
    pub image: Option<String>,
}

impl QuestItem {
    /// 報酬が Orbs か（_ORBS_RE = \borbs?\b, re.I の単語境界判定）。
    pub fn is_orbs(&self) -> bool {
        contains_orbs_word(&format!(
            "{} {} {}",
            self.reward_type, self.reward, self.title
        ))
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `\borbs?\b`（大文字小文字を区別しない）の単語境界マッチ。
fn contains_orbs_word(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        if !chars[i].eq_ignore_ascii_case(&'o') {
            continue;
        }
        if i > 0 && is_word_char(chars[i - 1]) {
            continue;
        }
        let at = |j: usize| chars.get(j).copied().unwrap_or('\0');
        if !at(i + 1).eq_ignore_ascii_case(&'r') || !at(i + 2).eq_ignore_ascii_case(&'b') {
            continue;
        }
        // 貪欲に 's' を取り、失敗したら 's' なしで境界を見る（正規表現の後退）
        if at(i + 3).eq_ignore_ascii_case(&'s') {
            match chars.get(i + 4) {
                None => return true,
                Some(c) if !is_word_char(*c) => return true,
                _ => {}
            }
        }
        match chars.get(i + 3) {
            None => return true,
            Some(c) if !is_word_char(*c) => return true,
            _ => {}
        }
    }
    false
}

/// Obj でなければ空 Obj として扱う（cfg.get(...) if isinstance(...) else {}）。
fn as_obj(value: Option<&Json>) -> Option<&Json> {
    value.filter(|v| matches!(v, Json::Obj(_)))
}

/// _quest_from_discord: Discord 公式形式の1行を QuestItem に変換する。
fn quest_from_discord(row: &Json) -> Option<QuestItem> {
    let cfg = as_obj(row.get("config")).unwrap_or(row);
    let raw_id = match row.get("id") {
        Some(v) if v.truthy() => Some(v),
        _ => cfg.get("id"),
    };
    let raw_id = validate_id(raw_id)?;
    if matches!(row.get("preview"), Some(Json::Bool(true))) {
        return None;
    }
    if let Some(Json::Arr(features)) = cfg.get("features") {
        if features.iter().any(|f| py_num_eq(Some(f), 21.0)) {
            return None;
        }
    }
    let empty = Json::Obj(Vec::new());
    let msgs = as_obj(cfg.get("messages")).unwrap_or(&empty);
    let rewards_cfg = as_obj(cfg.get("rewards_config")).unwrap_or(&empty);
    let rewards: Vec<&Json> = match rewards_cfg.get("rewards") {
        Some(Json::Arr(list)) => list.iter().filter(|r| matches!(r, Json::Obj(_))).collect(),
        _ => Vec::new(),
    };
    let mut orbs: i64 = 0;
    let mut names: Vec<String> = Vec::new();
    let mut reward_type = String::new();
    for r in rewards {
        let qty_int = match r.get("orb_quantity") {
            Some(Json::Int(n)) => Some(*n),
            _ => None,
        };
        if py_num_eq(r.get("type"), 4.0) || qty_int.map(|q| q > 0).unwrap_or(false) {
            reward_type = "orbs".to_string();
            if let Some(q) = qty_int {
                orbs = orbs.max(q);
            }
        } else if reward_type.is_empty() {
            if let Some(t) = r.get("type") {
                if !matches!(t, Json::Null) {
                    reward_type = py_str_of_truthy(t);
                }
            }
        }
        let r_msgs = as_obj(r.get("messages")).unwrap_or(&empty);
        if let Some(name) = r_msgs.get("name") {
            if name.truthy() {
                names.push(py_str_of_truthy(name));
            }
        }
    }
    let mut parts: Vec<String> = Vec::new();
    if orbs != 0 {
        parts.push(format!("{} Orbs", group_thousands(orbs)));
    }
    for n in &names {
        if !(orbs != 0 && n.to_lowercase().contains("orb")) {
            parts.push(n.clone());
        }
    }
    let cta = as_obj(cfg.get("cta_config")).unwrap_or(&empty);
    Some(QuestItem {
        id: take_chars(&raw_id, 100),
        title: take_chars(py_str_or_empty(msgs.get("quest_name")).trim(), 200),
        url: quest_http_url(cta.get("link")).unwrap_or_default(),
        reward: take_chars(&parts.join(", "), 100),
        reward_type,
        game: take_chars(py_str_or_empty(msgs.get("game_title")).trim(), 100),
        ends_at: match cfg.get("expires_at") {
            Some(v) if v.truthy() => Some(py_str_of_truthy(v)),
            _ => None,
        },
        image: None,
    })
}

fn json_feed_error(size: usize, detail: &str) -> QuestError {
    QuestError(format!(
        "フィードのJSONを解析できませんでした（{}バイト受信: {detail}）。",
        group_thousands(size as i64)
    ))
}

/// parse_quest_feed: フィード（JSON / RSS 2.0）を QuestItem のリストにする。
pub fn parse_quest_feed(data: &[u8]) -> Result<Vec<QuestItem>, QuestError> {
    let data = strip_bom(data);
    let first = data.iter().find(|b| !b.is_ascii_whitespace());
    if first != Some(&b'{') && first != Some(&b'[') {
        // RSS 2.0 フォールバック（Python 版 parse_rss_feed 共用）。
        let text = std::str::from_utf8(data).map_err(|_| {
            QuestError("フィードを解析できませんでした（JSONまたはRSS 2.0に対応）。".to_string())
        })?;
        let (_, rss_items) = super::sns::parse_rss_feed(text).map_err(|_| {
            QuestError("フィードを解析できませんでした（JSONまたはRSS 2.0に対応）。".to_string())
        })?;
        return Ok(rss_items
            .iter()
            .map(|item| QuestItem {
                id: take_chars(&item.id, 100),
                title: take_chars(item.title.lines().next().unwrap_or(""), 200),
                url: quest_http_url(Some(&Json::Str(item.url.clone()))).unwrap_or_default(),
                ..Default::default()
            })
            .collect());
    }
    let text =
        std::str::from_utf8(data).map_err(|e| json_feed_error(data.len(), &e.to_string()))?;
    let payload = parse_json(text)
        .ok_or_else(|| json_feed_error(data.len(), "JSONの構文を解釈できませんでした"))?;
    let rows: Vec<Json> = match &payload {
        Json::Arr(rows) => rows.clone(),
        Json::Obj(_) => {
            let mut found: Option<Vec<Json>> = None;
            for key in ["quests", "data", "items", "results"] {
                if let Some(Json::Arr(rows)) = payload.get(key) {
                    found = Some(rows.clone());
                    break;
                }
            }
            match found {
                Some(rows) => rows,
                None => {
                    let values: Vec<Json> = match &payload {
                        Json::Obj(pairs) => pairs.iter().map(|(_, v)| v.clone()).collect(),
                        _ => Vec::new(),
                    };
                    if !values.is_empty() && values.iter().all(|v| matches!(v, Json::Obj(_))) {
                        values
                    } else {
                        return Err(QuestError(
                            "JSONは配列、または {\"quests\": [...]} の形式にしてください。"
                                .to_string(),
                        ));
                    }
                }
            }
        }
        _ => {
            return Err(QuestError(
                "JSONは配列、または {\"quests\": [...]} の形式にしてください。".to_string(),
            ))
        }
    };
    let mut items: Vec<QuestItem> = Vec::new();
    for row in &rows {
        if !matches!(row, Json::Obj(_)) {
            continue;
        }
        let is_discord = as_obj(row.get("config")).is_some()
            || row.get("rewards_config").is_some()
            || as_obj(row.get("messages")).is_some();
        if is_discord {
            if let Some(item) = quest_from_discord(row) {
                items.push(item);
            }
            continue;
        }
        let raw_id = match validate_id(row.get("id")) {
            Some(id) => id,
            None => continue,
        };
        let title_source = ["title", "name", "quest_name"]
            .iter()
            .filter_map(|key| row.get(key))
            .find(|v| v.truthy());
        items.push(QuestItem {
            id: take_chars(&raw_id, 100),
            title: take_chars(py_str_or_empty(title_source).trim(), 200),
            url: quest_http_url(row.get("url")).unwrap_or_default(),
            reward: take_chars(py_str_or_empty(row.get("reward")).trim(), 100),
            reward_type: take_chars(py_str_or_empty(row.get("reward_type")).trim(), 30),
            game: take_chars(py_str_or_empty(row.get("game")).trim(), 100),
            ends_at: match row.get("ends_at") {
                Some(v) if v.truthy() => Some(py_str_of_truthy(v)),
                _ => None,
            },
            image: quest_http_url(row.get("image")),
        });
    }
    if !rows.is_empty() && items.is_empty() {
        let sample_keys = rows
            .iter()
            .find_map(|r| match r {
                Json::Obj(pairs) => Some(
                    pairs
                        .iter()
                        .take(12)
                        .map(|(k, _)| k.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                _ => None,
            })
            .unwrap_or_else(|| "?".to_string());
        return Err(QuestError(format!(
            "Questの形式を認識できませんでした（先頭項目のキー: {sample_keys}）。"
        )));
    }
    Ok(items)
}

// ---------------------------------------------------------------------
// 設定の検証（get_quest_settings）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct QuestSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub role_id: Option<i64>,
    pub orbs_only: bool,
    pub primed: bool,
    pub seen: Vec<String>,
}

/// common._support_int: bool でない int だけを通す。
fn support_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// get_quest_settings: 保存済みの生 dict を検証済み設定に整える。
pub fn get_quest_settings(raw: Option<&Json>) -> QuestSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|r| r.get(key));
    let mut seen: Vec<String> = match get("seen") {
        Some(Json::Arr(list)) => list
            .iter()
            .filter_map(|v| match v {
                Json::Str(s) => Some(s.clone()),
                Json::Int(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if seen.len() > QUEST_MAX_SEEN {
        seen = seen[seen.len() - QUEST_MAX_SEEN..].to_vec();
    }
    QuestSettings {
        enabled: matches!(get("enabled"), Some(Json::Bool(true))),
        channel_id: support_int(get("channel_id")),
        role_id: support_int(get("role_id")),
        orbs_only: matches!(get("orbs_only"), Some(Json::Bool(true))),
        primed: matches!(get("primed"), Some(Json::Bool(true))),
        seen,
    }
}

// ---------------------------------------------------------------------
// 取得失敗時の遅延計算（QuestFetcher._fail / _defer）
// ---------------------------------------------------------------------

/// _fail の遅延秒: retry_after があればそれ、無ければ
/// min(3600, 900 * 2^失敗回数)。いずれも下限はポーリング間隔。
/// `failures` はインクリメント後の失敗回数。
pub fn failure_delay(failures: u32, retry_after: Option<f64>) -> f64 {
    let delay = match retry_after {
        Some(r) if r != 0.0 => r,
        _ => (QUEST_POLL_SECONDS as f64 * 2f64.powi(failures as i32)).min(3600.0),
    };
    delay.max(QUEST_POLL_SECONDS as f64)
}

/// _defer のジッタ適用（random.uniform(1.0, 1.3) 倍）。
pub fn defer_seconds(delay: f64, rng: &mut impl Rng) -> f64 {
    delay * rng.gen_range(1.0..=1.3)
}

// ---------------------------------------------------------------------
// 巡回計画（_quest_poll_guild の既読・新着計算）
// ---------------------------------------------------------------------

/// 巡回対象の1件（ends_epoch は sns_epoch の結果を配線側が付けたもの）。
#[derive(Debug, Clone)]
pub struct PollItem<'a> {
    pub item: &'a QuestItem,
    pub ends_epoch: Option<i64>,
}

/// plan_poll の結果。
#[derive(Debug, Clone, PartialEq)]
pub enum PollPlan {
    /// フィードが空: 既読を触らない
    NoItems,
    /// 初回シード: この seen を保存し primed=true にする（送信なし）
    Primed { seen: Vec<String> },
    /// 新着なし: seen_update が Some のときだけ保存する
    NoFresh { seen_update: Option<Vec<String>> },
    /// 送信対象あり: 送信できた ID を finalize_seen で既読に足す
    Send {
        to_send: Vec<QuestItem>,
        base_keep: Vec<String>,
    },
}

fn dedup_ordered(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    out
}

fn tail_max_seen(values: Vec<String>) -> Vec<String> {
    if values.len() > QUEST_MAX_SEEN {
        values[values.len() - QUEST_MAX_SEEN..].to_vec()
    } else {
        values
    }
}

/// _quest_poll_guild の計算部: 既読(seen)の剪定・新着の選別・
/// 言語圏フィルタ・Orbs 絞り込み・送信上限の適用までを計画する。
/// チャンネルの解決と実送信は配線側の責務（Python 版でも送信失敗時は
/// 既読を進めない。送信できた ID は finalize_seen に渡す）。
pub fn plan_poll(
    seen_before: &[String],
    primed: bool,
    items: &[PollItem],
    regions: &BTreeMap<String, QuestRegion>,
    countries: &BTreeSet<String>,
    orbs_only: bool,
    now: f64,
) -> PollPlan {
    if items.is_empty() {
        return PollPlan::NoItems;
    }
    let live: Vec<&PollItem> = items
        .iter()
        .filter(|pi| {
            // (sns_epoch(ends_at) or now + 1) >= now
            let effective = match pi.ends_epoch {
                Some(e) if e != 0 => e as f64,
                _ => now + 1.0,
            };
            effective >= now
        })
        .collect();
    let live_ids: Vec<String> = live.iter().map(|pi| pi.item.id.clone()).collect();
    if !primed {
        return PollPlan::Primed {
            seen: tail_max_seen(dedup_ordered(&live_ids)),
        };
    }
    let mut keep: Vec<String> = dedup_ordered(seen_before)
        .into_iter()
        .filter(|sid| live_ids.contains(sid))
        .collect();
    let mut fresh: Vec<&PollItem> = live
        .iter()
        .filter(|pi| !keep.contains(&pi.item.id))
        .copied()
        .collect();
    // ギルドの言語圏で提供されていないQuestは通知せず既読にする
    // （Python 版では同じブロックが2回書かれているが、2回目は無変化）
    if !regions.is_empty() && !fresh.is_empty() && !countries.is_empty() {
        let blocked: Vec<String> = fresh
            .iter()
            .filter(|pi| match regions.get(&pi.item.id) {
                Some(region) => !region.available_in(countries),
                None => false,
            })
            .map(|pi| pi.item.id.clone())
            .collect();
        if !blocked.is_empty() {
            keep.extend(blocked.iter().cloned());
            fresh.retain(|pi| !blocked.contains(&pi.item.id));
        }
    }
    if fresh.is_empty() {
        return PollPlan::NoFresh {
            seen_update: if keep.len() != seen_before.len() {
                Some(tail_max_seen(keep))
            } else {
                None
            },
        };
    }
    if orbs_only {
        let non_orbs: Vec<String> = fresh
            .iter()
            .filter(|pi| !pi.item.is_orbs())
            .map(|pi| pi.item.id.clone())
            .collect();
        keep.extend(non_orbs);
        fresh.retain(|pi| pi.item.is_orbs());
    }
    // 期限の早い順（sns_epoch が無いものは 0 = 最優先側）
    let mut fresh: Vec<&PollItem> = fresh;
    fresh.sort_by_key(|pi| pi.ends_epoch.unwrap_or(0));
    if fresh.len() > QUEST_MAX_SEND_PER_CYCLE {
        let overflow = fresh.len() - QUEST_MAX_SEND_PER_CYCLE;
        keep.extend(fresh[..overflow].iter().map(|pi| pi.item.id.clone()));
        fresh = fresh[overflow..].to_vec();
    }
    PollPlan::Send {
        to_send: fresh.iter().map(|pi| pi.item.clone()).collect(),
        base_keep: keep,
    }
}

/// 送信済み ID を base_keep に足して最終的な seen を作る
/// （Python 版の finally 保存: dedup して末尾 QUEST_MAX_SEEN 件）。
pub fn finalize_seen(base_keep: &[String], sent_ids: &[String]) -> Vec<String> {
    let mut keep: Vec<String> = base_keep.to_vec();
    keep.extend(sent_ids.iter().cloned());
    tail_max_seen(dedup_ordered(&keep))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn countries(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn language_countries_oracle() {
        // Python 原本（quest_language_countries）の実行結果
        assert_eq!(quest_language_countries(Some("ja")), countries(&["JP"]));
        assert_eq!(quest_language_countries(Some("en-US")), countries(&["US"]));
        assert_eq!(
            quest_language_countries(Some("zh_TW")),
            countries(&["HK", "TW"])
        );
        assert_eq!(
            quest_language_countries(Some("EN")),
            countries(&["AU", "CA", "GB", "IE", "NZ", "US"])
        );
        assert_eq!(quest_language_countries(Some("zh-Hant-TW")), countries(&[]));
        assert_eq!(quest_language_countries(Some("xx")), countries(&[]));
        assert_eq!(quest_language_countries(Some("")), countries(&[]));
        assert_eq!(quest_language_countries(None), countries(&[]));
        assert_eq!(quest_language_countries(Some("j")), countries(&[]));
        assert_eq!(quest_language_countries(Some("ja-JP")), countries(&["JP"]));
        assert_eq!(
            quest_language_countries(Some("es-419")),
            countries(&["AR", "CL", "CO", "MX"])
        );
        assert_eq!(quest_language_countries(Some("pt-br")), countries(&["BR"]));
        assert_eq!(
            quest_language_countries(Some("fr")),
            countries(&["BE", "CA", "CH", "FR"])
        );
        assert_eq!(quest_language_countries(Some("en_us")), countries(&["US"]));
        assert_eq!(quest_language_countries(Some("  ja  ")), countries(&["JP"]));
        assert_eq!(quest_language_countries(Some("ja-")), countries(&[]));
        assert_eq!(quest_feed_url(), QUEST_FEED_URL);
    }

    #[test]
    fn regions_oracle() {
        let data = r#"{"quests": [
            {"id": "q1", "regions": ["JP", "uk", "us"], "is_global": false},
            {"id": "q2", "regions": {"include": ["US"], "exclude": ["US"]}},
            {"id": 123, "regions": [], "is_global": true},
            {"id": "", "regions": ["JP"]},
            {"id": true, "regions": ["JP"]},
            {"id": "q3"},
            "junk"
        ]}"#
        .as_bytes();
        let regions = parse_quest_regions(data).unwrap();
        // Python 原本の実行結果
        assert_eq!(regions.len(), 4);
        assert_eq!(regions["q1"].include, countries(&["GB", "JP", "US"]));
        assert_eq!(regions["q2"].include, countries(&["US"]));
        assert_eq!(regions["q2"].exclude, countries(&["US"]));
        assert!(regions["123"].is_global);
        assert_eq!(regions["q3"], QuestRegion::default());
        // BOM 付きでも読める
        let mut bom = b"\xef\xbb\xbf".to_vec();
        bom.extend_from_slice(data);
        assert_eq!(parse_quest_regions(&bom).unwrap().len(), 4);
        // エラー系
        assert!(parse_quest_regions(b"not json")
            .unwrap_err()
            .0
            .starts_with("リージョン情報のJSONを解析できませんでした"));
        assert_eq!(
            parse_quest_regions(r#"{"x": 1}"#.as_bytes()).unwrap_err().0,
            "リージョン情報の形式を認識できませんでした。"
        );
    }

    #[test]
    fn region_available_oracle() {
        let r = |include: &[&str], exclude: &[&str], global: bool| QuestRegion {
            include: countries(include),
            exclude: countries(exclude),
            is_global: global,
        };
        assert!(r(&[], &[], false).available_in(&countries(&["JP"])));
        assert!(r(&["JP", "US"], &[], false).available_in(&countries(&["JP"])));
        assert!(!r(&["US"], &[], false).available_in(&countries(&["JP"])));
        assert!(r(&[], &["JP"], false).available_in(&countries(&["JP", "US"])));
        assert!(!r(&[], &["JP"], false).available_in(&countries(&["JP"])));
        assert!(r(&[], &[], true).available_in(&countries(&["JP"])));
        assert!(!r(&["JP"], &[], false).available_in(&countries(&[])));
    }

    #[test]
    fn http_url_oracle() {
        let s = |v: &str| Json::Str(v.to_string());
        assert_eq!(
            quest_http_url(Some(&s("https://example.com/x"))).as_deref(),
            Some("https://example.com/x")
        );
        assert_eq!(
            quest_http_url(Some(&s(" http://a.b/c "))).as_deref(),
            Some("http://a.b/c")
        );
        assert_eq!(quest_http_url(Some(&s("ftp://x"))), None);
        assert_eq!(quest_http_url(Some(&s("javascript:alert(1)"))), None);
        assert_eq!(quest_http_url(Some(&s(""))), None);
        assert_eq!(quest_http_url(None), None);
        let long = format!("https://{}", "a".repeat(600));
        assert_eq!(
            quest_http_url(Some(&s(&long))).unwrap().chars().count(),
            500
        );
    }

    #[test]
    fn feed_discord_oracle() {
        let data = r#"{"quests": [
            {"id": "111", "config": {
                "messages": {"quest_name": "クエストA", "game_title": "ゲームA"},
                "rewards_config": {"rewards": [
                    {"type": 4, "orb_quantity": 700, "messages": {"name": "700 Orbs"}},
                    {"type": 1, "messages": {"name": "特別スキン"}}
                ]},
                "cta_config": {"link": "https://discord.com/quests/111"},
                "expires_at": "2026-12-31T00:00:00Z",
                "features": [1, 2]
            }},
            {"id": "222", "preview": true, "config": {"messages": {"quest_name": "プレビュー"}}},
            {"id": "333", "config": {"messages": {"quest_name": "対象外"}, "features": [21]}},
            {"id": "444", "config": {
                "messages": {"quest_name": "クエストD"},
                "rewards_config": {"rewards": [{"type": 2, "messages": {"name": "アバター"}}]}
            }}
        ]}"#
        .as_bytes();
        let items = parse_quest_feed(data).unwrap();
        // Python 原本の実行結果（preview と features:21 は除外）
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "111");
        assert_eq!(items[0].title, "クエストA");
        assert_eq!(items[0].reward, "700 Orbs, 特別スキン");
        assert_eq!(items[0].reward_type, "orbs");
        assert_eq!(items[0].game, "ゲームA");
        assert_eq!(items[0].url, "https://discord.com/quests/111");
        assert_eq!(items[0].ends_at.as_deref(), Some("2026-12-31T00:00:00Z"));
        assert!(items[0].is_orbs());
        assert_eq!(items[1].id, "444");
        assert_eq!(items[1].reward, "アバター");
        assert_eq!(items[1].reward_type, "2");
        assert!(!items[1].is_orbs());
    }

    #[test]
    fn feed_flat_and_errors_oracle() {
        let data = r#"[
            {"id": "f1", "title": "フラットA", "url": "https://e/f1", "reward": "100 Orbs",
             "reward_type": "orbs", "game": "G", "ends_at": "2026-12-01", "image": "https://e/img"},
            {"id": "f2", "name": "名前フォールバック"},
            {"id": true},
            {"name": "IDなし"}
        ]"#
        .as_bytes();
        let items = parse_quest_feed(data).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "フラットA");
        assert_eq!(items[0].image.as_deref(), Some("https://e/img"));
        assert_eq!(items[0].ends_at.as_deref(), Some("2026-12-01"));
        assert_eq!(items[1].title, "名前フォールバック");
        // BOM
        let mut bom = b"\xef\xbb\xbf".to_vec();
        bom.extend_from_slice(data);
        assert_eq!(parse_quest_feed(&bom).unwrap().len(), 2);
        // エラー系（文言は Python 原本どおり。JSON 詳細部のみ差分あり）
        let bad = parse_quest_feed(b"{oops").unwrap_err();
        assert!(bad
            .0
            .starts_with("フィードのJSONを解析できませんでした（5バイト受信: "));
        assert_eq!(
            parse_quest_feed(r#"{"zzz": 1}"#.as_bytes()).unwrap_err().0,
            "JSONは配列、または {\"quests\": [...]} の形式にしてください。"
        );
        assert_eq!(
            parse_quest_feed(r#"[{"foo": 1}]"#.as_bytes())
                .unwrap_err()
                .0,
            "Questの形式を認識できませんでした（先頭項目のキー: foo）。"
        );
        assert_eq!(parse_quest_feed(b"[]").unwrap().len(), 0);
        // 非JSONは RSS 2.0 フォールバックで解釈する（空の RSS は空リスト、
        // 壊れた XML は Python 版と同じエラー文）。
        assert_eq!(parse_quest_feed(b"<rss></rss>").unwrap().len(), 0);
        assert_eq!(
            parse_quest_feed(b"<rss><channel>").unwrap_err().0,
            "フィードを解析できませんでした（JSONまたはRSS 2.0に対応）。"
        );
        let rss = concat!(
            "<rss version=\"2.0\"><channel><title>Quests</title>",
            "<item><title>First line\nsecond</title>",
            "<link>https://example.com/status/123</link>",
            "<pubDate>Mon, 01 Jan 2026 00:00:00 GMT</pubDate></item>",
            "</channel></rss>"
        );
        let items = parse_quest_feed(rss.as_bytes()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "123");
        assert_eq!(items[0].title, "First line");
        assert_eq!(items[0].url, "https://example.com/status/123");
    }

    #[test]
    fn is_orbs_oracle() {
        // Python 原本（QuestItem.is_orbs）の実行結果
        let mk = |title: &str, reward: &str, reward_type: &str| QuestItem {
            title: title.to_string(),
            reward: reward.to_string(),
            reward_type: reward_type.to_string(),
            ..Default::default()
        };
        assert!(!mk("通常", "", "").is_orbs());
        assert!(!mk("Orbsゲット", "", "").is_orbs());
        assert!(mk("", "500 Orbs", "").is_orbs());
        assert!(mk("", "", "orbs").is_orbs());
        assert!(!mk("orbits", "", "").is_orbs());
        assert!(!mk("", "Orbital", "").is_orbs());
        assert!(mk("ORB", "", "").is_orbs());
        assert!(mk("", "an orb!", "").is_orbs());
        assert_eq!(group_thousands(700), "700");
        assert_eq!(group_thousands(1000), "1,000");
        assert_eq!(group_thousands(1234567), "1,234,567");
    }

    #[test]
    fn settings_oracle() {
        // Python 原本（get_quest_settings）の実行結果
        let none = get_quest_settings(None);
        assert_eq!(
            none,
            QuestSettings {
                enabled: false,
                channel_id: None,
                role_id: None,
                orbs_only: false,
                primed: false,
                seen: vec![]
            }
        );
        let full = get_quest_settings(Some(&Json::Obj(vec![
            ("enabled".into(), Json::Bool(true)),
            ("channel_id".into(), Json::Int(123)),
            ("role_id".into(), Json::Str("456".into())),
            ("orbs_only".into(), Json::Bool(true)),
            ("primed".into(), Json::Bool(true)),
            (
                "seen".into(),
                Json::Arr(vec![
                    Json::Str("a".into()),
                    Json::Int(5),
                    Json::Bool(true),
                    Json::Null,
                    Json::Str("b".into()),
                ]),
            ),
        ])));
        assert!(full.enabled && full.orbs_only && full.primed);
        assert_eq!(full.channel_id, Some(123));
        assert_eq!(full.role_id, None);
        assert_eq!(full.seen, vec!["a", "5", "b"]);
        let truthy_primed =
            get_quest_settings(Some(&Json::Obj(vec![("primed".into(), Json::Int(1))])));
        assert!(!truthy_primed.primed);
        // seen は末尾 2000 件に切り詰め
        let big = Json::Obj(vec![(
            "seen".into(),
            Json::Arr((0..2500).map(|i| Json::Str(i.to_string())).collect()),
        )]);
        let capped = get_quest_settings(Some(&big));
        assert_eq!(capped.seen.len(), 2000);
        assert_eq!(capped.seen[0], "500");
        assert_eq!(capped.seen[1999], "2499");
    }

    #[test]
    fn failure_delay_calc() {
        use rand::SeedableRng;
        // _fail: delay = retry_after or min(3600, 900 * 2**failures); 下限 900
        assert_eq!(failure_delay(1, None), 1800.0);
        assert_eq!(failure_delay(2, None), 3600.0);
        assert_eq!(failure_delay(3, None), 3600.0);
        assert_eq!(failure_delay(1, Some(120.0)), 900.0);
        assert_eq!(failure_delay(1, Some(5000.0)), 5000.0);
        assert_eq!(failure_delay(1, Some(0.0)), 1800.0);
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        for _ in 0..50 {
            let d = defer_seconds(1000.0, &mut rng);
            assert!((1000.0..=1300.0).contains(&d));
        }
    }

    fn quest_item(id: &str) -> QuestItem {
        QuestItem {
            id: id.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn plan_poll_flow() {
        let regions: BTreeMap<String, QuestRegion> = BTreeMap::new();
        let countries = countries(&["JP"]);
        let items_a = [quest_item("a"), quest_item("b")];
        let poll: Vec<PollItem> = items_a
            .iter()
            .map(|i| PollItem {
                item: i,
                ends_epoch: None,
            })
            .collect();
        // フィードが空なら何もしない
        assert_eq!(
            plan_poll(&[], true, &[], &regions, &countries, false, 1000.0),
            PollPlan::NoItems
        );
        // 初回はシードのみ
        assert_eq!(
            plan_poll(&[], false, &poll, &regions, &countries, false, 1000.0),
            PollPlan::Primed {
                seen: vec!["a".to_string(), "b".to_string()]
            }
        );
        // 新着なし・seen 変化なし
        assert_eq!(
            plan_poll(
                &["a".into(), "b".into()],
                true,
                &poll,
                &regions,
                &countries,
                false,
                1000.0
            ),
            PollPlan::NoFresh { seen_update: None }
        );
        // 新着あり
        match plan_poll(
            &["a".into()],
            true,
            &poll,
            &regions,
            &countries,
            false,
            1000.0,
        ) {
            PollPlan::Send { to_send, base_keep } => {
                assert_eq!(to_send.len(), 1);
                assert_eq!(to_send[0].id, "b");
                assert_eq!(base_keep, vec!["a".to_string()]);
                assert_eq!(
                    finalize_seen(&base_keep, &["b".to_string()]),
                    vec!["a", "b"]
                );
            }
            other => panic!("expected Send, got {other:?}"),
        }
        // フィードから消えた ID は seen から剪定される
        let only_a: Vec<PollItem> = poll[..1]
            .iter()
            .map(|p| PollItem {
                item: p.item,
                ends_epoch: None,
            })
            .collect();
        assert_eq!(
            plan_poll(
                &["a".into(), "x".into()],
                true,
                &only_a,
                &regions,
                &countries,
                false,
                1000.0
            ),
            PollPlan::NoFresh {
                seen_update: Some(vec!["a".to_string()])
            }
        );
    }

    #[test]
    fn plan_poll_filters() {
        let regions: BTreeMap<String, QuestRegion> = [(
            "blocked".to_string(),
            QuestRegion {
                include: countries(&["US"]),
                exclude: Default::default(),
                is_global: false,
            },
        )]
        .into_iter()
        .collect();
        let countries = countries(&["JP"]);
        // 言語圏外は通知せず既読へ
        let items = [quest_item("blocked"), quest_item("ok")];
        let poll: Vec<PollItem> = items
            .iter()
            .map(|i| PollItem {
                item: i,
                ends_epoch: None,
            })
            .collect();
        match plan_poll(&[], true, &poll, &regions, &countries, false, 1000.0) {
            PollPlan::Send { to_send, base_keep } => {
                assert_eq!(to_send.len(), 1);
                assert_eq!(to_send[0].id, "ok");
                assert_eq!(base_keep, vec!["blocked".to_string()]);
            }
            other => panic!("expected Send, got {other:?}"),
        }
        // orbs_only: 非Orbs は既読へ
        let mut orb = quest_item("orb");
        orb.reward = "100 Orbs".to_string();
        let plain = quest_item("plain");
        let items2 = [orb, plain];
        let poll2: Vec<PollItem> = items2
            .iter()
            .map(|i| PollItem {
                item: i,
                ends_epoch: None,
            })
            .collect();
        match plan_poll(&[], true, &poll2, &regions, &countries, true, 1000.0) {
            PollPlan::Send { to_send, base_keep } => {
                assert_eq!(to_send.len(), 1);
                assert_eq!(to_send[0].id, "orb");
                assert_eq!(base_keep, vec!["plain".to_string()]);
            }
            other => panic!("expected Send, got {other:?}"),
        }
        // 期限切れは live から外れる（過去の epoch）
        let items3 = [quest_item("old")];
        let poll3: Vec<PollItem> = items3
            .iter()
            .map(|i| PollItem {
                item: i,
                ends_epoch: Some(1),
            })
            .collect();
        assert_eq!(
            plan_poll(&[], false, &poll3, &regions, &countries, false, 1000.0),
            PollPlan::Primed { seen: vec![] }
        );
    }

    #[test]
    fn plan_poll_cap_and_sort() {
        let regions: BTreeMap<String, QuestRegion> = BTreeMap::new();
        let countries = countries(&["JP"]);
        // 7件の新着: 期限なし(None=0)が先、次に期限の早い順。上限5件を超えた分は既読へ
        let items: Vec<QuestItem> = (0..7).map(|i| quest_item(&format!("q{i}"))).collect();
        let epochs = [
            None,
            Some(500),
            Some(300),
            None,
            Some(900),
            Some(100),
            Some(700),
        ];
        let poll: Vec<PollItem> = items
            .iter()
            .zip(epochs.iter())
            .map(|(item, e)| PollItem {
                item,
                ends_epoch: *e,
            })
            .collect();
        match plan_poll(&[], true, &poll, &regions, &countries, false, 50.0) {
            PollPlan::Send { to_send, base_keep } => {
                // ソート順: q0(None), q3(None), q5(100), q2(300), q1(500), q6(700), q4(900)
                // 先頭2件 (q0, q3) が上限超過で既読へ、残り5件を送信
                assert_eq!(base_keep, vec!["q0".to_string(), "q3".to_string()]);
                let sent: Vec<&str> = to_send.iter().map(|i| i.id.as_str()).collect();
                assert_eq!(sent, vec!["q5", "q2", "q1", "q6", "q4"]);
            }
            other => panic!("expected Send, got {other:?}"),
        }
    }
}
