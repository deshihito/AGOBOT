//! チケットツールの設定整形・種別テキスト解析・トランスクリプト整形の
//! 純粋ロジック。
//! 元: core/support/ticket/cog.py
//!
//! 対象外: パネル/ルームの Discord 配線（View・Modal・チャンネル作成）、
//! 設定の保存そのもの。種別 ID の採番（Python 版は uuid4）は引数の
//! id_gen で注入する。
//!
//! Python 版との差分:
//! - build_transcript の時刻は UTC の UNIX 秒で受け、Python の
//!   astimezone(UTC) 表示に合わせる。
//! - isdigit 判定は ASCII／全角数字のみ（Python の str.isdigit は
//!   他の Unicode 数字も受ける）。
//! - 種別名の重複判定は to_lowercase で代用（Python の casefold は
//!   ß→ss 等も変換する）。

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

fn py_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{001C}'..='\u{001F}').contains(&c))
}

fn py_truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Python の str(value)（スカラーのみ。再現できない型は空文字）。
fn py_str(value: &Json) -> String {
    match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => {
            if *n == n.trunc() && n.abs() < 1e16 {
                format!("{n:.1}")
            } else {
                format!("{n}")
            }
        }
        Json::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Json::Null => "None".to_string(),
        _ => String::new(),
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

// ---------------------------------------------------------------------
// 定数と型
// ---------------------------------------------------------------------

pub const TICKET_SECTION: &str = "ticket";
pub const TICKET_MODE_THREAD: &str = "thread";
pub const TICKET_MODE_CHANNEL: &str = "channel";
pub const TICKET_DELETE_OPTIONS: [i64; 5] = [0, 3600, 86400, 3 * 86400, 7 * 86400];
pub const MAX_TICKET_TYPES: usize = 5;
pub const TRANSCRIPT_LIMIT: usize = 200;

pub fn ticket_delete_label(value: i64) -> Option<&'static str> {
    match value {
        0 => Some("無効"),
        3600 => Some("1時間"),
        86400 => Some("1日"),
        259200 => Some("3日"),
        604800 => Some("7日"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TicketType {
    pub id: String,
    pub name: String,
    pub category_id: Option<i64>,
    pub operator_role_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TicketSettings {
    pub enabled: bool,
    pub panel_channel_id: Option<i64>,
    pub panel_message_id: Option<i64>,
    pub mode: String,
    pub category_id: Option<i64>,
    pub viewer_role_ids: Vec<i64>,
    pub viewer_user_ids: Vec<i64>,
    pub operator_role_ids: Vec<i64>,
    pub operator_user_ids: Vec<i64>,
    pub delete_after: i64,
    pub user_manage: bool,
    pub types: Vec<TicketType>,
    pub transcript_channel_id: Option<i64>,
    /// (種別ID文字列, 担当ユーザーID)。Python 版 dict の挿入順を保持。
    pub assignments: Vec<(String, i64)>,
}

// ---------------------------------------------------------------------
// 整形ロジック
// ---------------------------------------------------------------------

/// 正の int（bool 除外）を重複なしで集める。
pub fn int_list(value: Option<&Json>, limit: usize) -> Vec<i64> {
    let mut result = Vec::new();
    if let Some(Json::Arr(items)) = value {
        for item in items {
            if let Json::Int(n) = item {
                if *n > 0 && !result.contains(n) {
                    result.push(*n);
                }
            }
            if result.len() >= limit {
                break;
            }
        }
    }
    result
}

fn positive_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) if *n > 0 => Some(*n),
        _ => None,
    }
}

pub fn normalize_types(
    value: Option<&Json>,
    id_gen: &mut dyn FnMut() -> String,
) -> Vec<TicketType> {
    let mut result: Vec<TicketType> = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();
    if let Some(Json::Arr(items)) = value {
        for item in items {
            if !matches!(item, Json::Obj(_)) {
                continue;
            }
            let name_raw = match item.get("name") {
                Some(v) if v.truthy() => py_str(v),
                _ => String::new(),
            };
            let name = py_truncate(py_trim(&name_raw), 20);
            if name.is_empty() {
                continue;
            }
            let folded = name.to_lowercase();
            if seen_names.contains(&folded) {
                continue;
            }
            seen_names.push(folded);
            let id = match item.get("id") {
                Some(v) if v.truthy() => py_str(v),
                _ => id_gen(),
            };
            result.push(TicketType {
                id,
                name,
                category_id: positive_int(item.get("category_id")),
                operator_role_ids: int_list(item.get("operator_role_ids"), 25),
            });
            if result.len() >= MAX_TICKET_TYPES {
                break;
            }
        }
    }
    result
}

/// 種別の一括編集テキストを解析する。1行1種別: 名前 | カテゴリID | 操作ロールID,カンマ区切り。
pub fn parse_ticket_types(text: &str, id_gen: &mut dyn FnMut() -> String) -> Vec<TicketType> {
    let mut parsed: Vec<Json> = Vec::new();
    for line in text.lines() {
        let line = py_trim(line);
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(py_trim).collect();
        let name = parts.first().copied().unwrap_or("");
        let mut category_id: Option<i64> = None;
        if parts.len() > 1 {
            if let Some(v) = py_digit_value(parts[1]) {
                category_id = Some(v);
            }
        }
        let mut role_ids: Vec<i64> = Vec::new();
        if parts.len() > 2 {
            for token in parts[2].replace('、', ",").split(',') {
                let token = py_trim(token);
                if let Some(v) = py_digit_value(token) {
                    if v > 0 && !role_ids.contains(&v) {
                        role_ids.push(v);
                    }
                }
            }
        }
        parsed.push(Json::Obj(vec![
            ("id".to_string(), Json::Str(id_gen())),
            ("name".to_string(), Json::Str(name.to_string())),
            (
                "category_id".to_string(),
                category_id.map(Json::Int).unwrap_or(Json::Null),
            ),
            (
                "operator_role_ids".to_string(),
                Json::Arr(role_ids.into_iter().map(Json::Int).collect()),
            ),
        ]));
    }
    normalize_types(Some(&Json::Arr(parsed)), id_gen)
}

pub fn format_ticket_types(types: &[TicketType]) -> String {
    let mut lines = Vec::new();
    for item in types {
        let category = item.category_id.map(|c| c.to_string()).unwrap_or_default();
        let roles = item
            .operator_role_ids
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!("{} | {} | {}", item.name, category, roles));
    }
    lines.join("\n")
}

pub fn normalize_assignments(value: Option<&Json>) -> Vec<(String, i64)> {
    let mut result: Vec<(String, i64)> = Vec::new();
    if let Some(Json::Obj(pairs)) = value {
        for (key, user_id) in pairs {
            if py_digit_value(key).is_some() {
                if let Json::Int(n) = user_id {
                    if *n > 0 {
                        result.push((key.clone(), *n));
                    }
                }
            }
            if result.len() >= 200 {
                break;
            }
        }
    }
    result
}

fn settings_positive_id(raw: &Json, key: &str) -> Option<i64> {
    positive_int(raw.get(key))
}

/// get_ticket_settings: 保存済みセクション（Json）を整形済み設定にする。
pub fn get_ticket_settings(
    raw: Option<&Json>,
    id_gen: &mut dyn FnMut() -> String,
) -> TicketSettings {
    let empty = Json::Obj(vec![]);
    let raw = match raw {
        Some(r @ Json::Obj(_)) => r,
        _ => &empty,
    };
    let mode = match raw.get("mode") {
        Some(Json::Str(s)) if s == TICKET_MODE_THREAD || s == TICKET_MODE_CHANNEL => s.clone(),
        _ => TICKET_MODE_THREAD.to_string(),
    };
    let delete_after = {
        let candidate = match raw.get("delete_after") {
            Some(Json::Int(n)) => Some(*n),
            Some(Json::Num(n)) if *n == n.trunc() => Some(*n as i64),
            _ => None,
        };
        match candidate {
            Some(v) if TICKET_DELETE_OPTIONS.contains(&v) => v,
            _ => 0,
        }
    };
    let panel_message_id = match raw.get("panel_message_id") {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Bool(b)) => Some(*b as i64),
        _ => None,
    };
    TicketSettings {
        enabled: raw.get("enabled").map(|v| v.truthy()).unwrap_or(false),
        panel_channel_id: settings_positive_id(raw, "panel_channel_id"),
        panel_message_id,
        mode,
        category_id: settings_positive_id(raw, "category_id"),
        viewer_role_ids: int_list(raw.get("viewer_role_ids"), 25),
        viewer_user_ids: int_list(raw.get("viewer_user_ids"), 25),
        operator_role_ids: int_list(raw.get("operator_role_ids"), 25),
        operator_user_ids: int_list(raw.get("operator_user_ids"), 25),
        delete_after,
        user_manage: raw.get("user_manage").map(|v| v.truthy()).unwrap_or(false),
        types: normalize_types(raw.get("types"), id_gen),
        transcript_channel_id: settings_positive_id(raw, "transcript_channel_id"),
        assignments: normalize_assignments(raw.get("assignments")),
    }
}

/// _ticket_embed の description（設定サマリ文）。
pub fn settings_description(settings: &TicketSettings, notice: Option<&str>) -> String {
    let mode_label = if settings.mode == TICKET_MODE_THREAD {
        "プライベートスレッド"
    } else {
        "専用チャンネル"
    };
    let channel = settings
        .panel_channel_id
        .map(|c| format!("<#{c}>"))
        .unwrap_or_else(|| "未設定".to_string());
    let category = settings
        .category_id
        .map(|c| format!("<#{c}>"))
        .unwrap_or_else(|| "未設定".to_string());
    let transcript = settings
        .transcript_channel_id
        .map(|c| format!("<#{c}>"))
        .unwrap_or_else(|| "なし".to_string());
    let join_roles = |ids: &[i64]| {
        if ids.is_empty() {
            "なし".to_string()
        } else {
            ids.iter()
                .map(|x| format!("<@&{x}>"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let viewer_roles = join_roles(&settings.viewer_role_ids);
    let operator_roles = join_roles(&settings.operator_role_ids);
    let category_cell = if settings.mode == TICKET_MODE_CHANNEL {
        category
    } else {
        "不要".to_string()
    };
    let types_text = if settings.types.is_empty() {
        "なし".to_string()
    } else {
        settings
            .types
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{notice}状態: **{}**\nパネル設置先: {channel}\n設営タイプ: **{mode_label}**\nチャンネルカテゴリ: {category_cell}\n閲覧ロール: {viewer_roles}\n操作ロール: {operator_roles}\n自動削除: **{}**\n作成者のルーム操作: **{}**\n種別: {types_text}\n記録の保存先: {transcript}\n\nチケット作成者には必ず閲覧・発言権限が付与されます。",
        if settings.enabled { "オン" } else { "オフ" },
        ticket_delete_label(settings.delete_after).unwrap_or("無効"),
        if settings.user_manage { "許可" } else { "禁止" },
        notice = notice.map(|n| format!("{n}\n\n")).unwrap_or_default(),
    )
}

// ---------------------------------------------------------------------
// トランスクリプト
// ---------------------------------------------------------------------

/// build_transcript 用のメッセージ表現（時刻は UTC の UNIX 秒）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TranscriptMessage {
    pub created_epoch: Option<i64>,
    pub author_display_name: Option<String>,
    pub author_name: Option<String>,
    pub author_id: String,
    pub content: String,
    pub attachment_urls: Vec<String>,
}

fn format_stamp_utc(epoch: i64) -> String {
    let days = epoch.div_euclid(86400);
    let sod = epoch.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        sod / 3600,
        (sod % 3600) / 60
    )
}

/// メッセージ一覧をテキストのトランスクリプトにする。
pub fn build_transcript(messages: &[TranscriptMessage], room_id: i64) -> String {
    let mut lines = vec![format!("チケット {room_id} の記録（{}件）", messages.len())];
    for message in messages {
        let stamp = message
            .created_epoch
            .map(format_stamp_utc)
            .unwrap_or_else(|| "----".to_string());
        let name = message
            .author_display_name
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| message.author_name.clone().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| message.author_id.clone());
        let mut content = message.content.clone();
        let attachments: Vec<&str> = message
            .attachment_urls
            .iter()
            .map(|u| u.as_str())
            .filter(|u| !u.is_empty())
            .collect();
        if !attachments.is_empty() {
            let suffix = attachments
                .iter()
                .map(|u| format!("[添付: {u}]"))
                .collect::<Vec<_>>()
                .join(" ");
            content = if content.is_empty() {
                suffix
            } else {
                format!("{content} {suffix}")
            };
        }
        lines.push(format!("[{stamp}] {name}: {content}"));
    }
    lines.join("\n")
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

    fn counter_gen() -> impl FnMut() -> String {
        let mut n = 0u32;
        move || {
            n += 1;
            format!("{n:08x}")
        }
    }

    #[test]
    fn int_list_cases() {
        let v = j("[1, 2, 2, 0, -3, true, \"5\", 7]");
        assert_eq!(int_list(Some(&v), 25), [1, 2, 7]);
        assert_eq!(int_list(Some(&j("\"notlist\"")), 25), Vec::<i64>::new());
        assert_eq!(int_list(None, 25), Vec::<i64>::new());
        let big = Json::Arr((1..40).map(Json::Int).collect());
        assert_eq!(int_list(Some(&big), 25).len(), 25);
    }

    #[test]
    fn normalize_types_cases() {
        let v = j(r#"[
            {"id": "abc", "name": " 質問 ", "category_id": 555, "operator_role_ids": [10, 20, 10]},
            {"name": "質問", "category_id": 1},
            {"name": "bug", "category_id": true},
            {"name": "", "category_id": 1},
            {"id": 42, "name": "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "operator_role_ids": "bad"},
            {"name": "a"}, {"name": "b"}, {"name": "c"}, {"name": "d"}, {"name": "e"}, {"name": "f"},
            "junk"
        ]"#);
        let mut gen = counter_gen();
        let types = normalize_types(Some(&v), &mut gen);
        assert_eq!(types.len(), 5);
        assert_eq!(types[0].id, "abc");
        assert_eq!(types[0].name, "質問");
        assert_eq!(types[0].category_id, Some(555));
        assert_eq!(types[0].operator_role_ids, [10, 20]);
        assert_eq!(types[1].name, "bug");
        assert_eq!(types[1].category_id, None);
        assert_eq!(types[2].id, "42");
        assert_eq!(types[2].name.chars().count(), 20);
        assert_eq!(types[3].name, "a");
        assert_eq!(types[4].name, "b");
        assert!(normalize_types(Some(&j("{\"a\": 1}")), &mut counter_gen()).is_empty());
    }

    #[test]
    fn parse_and_format_types() {
        let mut gen = counter_gen();
        let parsed = parse_ticket_types(
            "問い合わせ | 123 | 10, 20、30\n\nバグ報告\n名前のみ | abc | \n 種別X | 999 | 0, -5, 7 \n重複 | 1 | 1\n重複 | 2 | 2",
            &mut gen,
        );
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].name, "問い合わせ");
        assert_eq!(parsed[0].category_id, Some(123));
        assert_eq!(parsed[0].operator_role_ids, [10, 20, 30]);
        assert_eq!(parsed[1].name, "バグ報告");
        assert_eq!(parsed[1].category_id, None);
        assert_eq!(parsed[3].name, "種別X");
        assert_eq!(parsed[3].operator_role_ids, [7]);
        assert_eq!(parsed[4].name, "重複");
        assert_eq!(parsed[4].category_id, Some(1));
        assert_eq!(
            format_ticket_types(&parsed),
            "問い合わせ | 123 | 10,20,30\nバグ報告 |  | \n名前のみ |  | \n種別X | 999 | 7\n重複 | 1 | 1"
        );
    }

    #[test]
    fn assignments_cases() {
        let v = j(r#"{"123": 456, "abc": 1, "7": true, "8": 0, "9": -2, "10": 20}"#);
        assert_eq!(
            normalize_assignments(Some(&v)),
            [("123".to_string(), 456), ("10".to_string(), 20)]
        );
        assert!(normalize_assignments(Some(&j("\"bad\""))).is_empty());
        assert!(normalize_assignments(None).is_empty());
    }

    #[test]
    fn settings_cases() {
        let raw = j(r#"{
            "enabled": 1, "panel_channel_id": 111, "panel_message_id": "222",
            "mode": "channel", "category_id": -5, "viewer_role_ids": [1, 2],
            "viewer_user_ids": "bad", "operator_role_ids": [], "operator_user_ids": [9],
            "delete_after": 3600, "user_manage": "yes",
            "types": [{"name": "t1"}], "transcript_channel_id": 333,
            "assignments": {"5": 6}
        }"#);
        let mut gen = counter_gen();
        let s = get_ticket_settings(Some(&raw), &mut gen);
        assert!(s.enabled);
        assert_eq!(s.panel_channel_id, Some(111));
        assert_eq!(s.panel_message_id, None);
        assert_eq!(s.mode, "channel");
        assert_eq!(s.category_id, None);
        assert_eq!(s.viewer_role_ids, [1, 2]);
        assert_eq!(s.operator_user_ids, [9]);
        assert_eq!(s.delete_after, 3600);
        assert!(s.user_manage);
        assert_eq!(s.types.len(), 1);
        assert_eq!(s.transcript_channel_id, Some(333));
        assert_eq!(s.assignments, [("5".to_string(), 6)]);

        let raw2 = j(r#"{"mode": "weird", "delete_after": 12345, "panel_message_id": 777}"#);
        let s2 = get_ticket_settings(Some(&raw2), &mut counter_gen());
        assert_eq!(s2.mode, "thread");
        assert_eq!(s2.delete_after, 0);
        assert_eq!(s2.panel_message_id, Some(777));

        let s3 = get_ticket_settings(None, &mut counter_gen());
        assert!(!s3.enabled);
        assert_eq!(s3.mode, "thread");
    }

    #[test]
    fn transcript_cases() {
        let messages = vec![
            TranscriptMessage {
                created_epoch: Some(1767323045), // 2026-01-02 03:04:05 UTC
                author_display_name: Some("Disp".into()),
                author_name: Some("nm".into()),
                author_id: "1".into(),
                content: "hello".into(),
                attachment_urls: vec!["https://a/b.png".into(), "".into()],
            },
            TranscriptMessage {
                created_epoch: None,
                author_display_name: None,
                author_name: Some("fallback".into()),
                author_id: "2".into(),
                content: "".into(),
                attachment_urls: vec![],
            },
            TranscriptMessage {
                created_epoch: Some(1767322800), // 2026-01-02 12:00 +09:00 = 03:00 UTC
                author_display_name: None,
                author_name: None,
                author_id: "99".into(),
                content: "x".into(),
                attachment_urls: vec![],
            },
        ];
        assert_eq!(
            build_transcript(&messages, 4242),
            "チケット 4242 の記録（3件）\n[2026-01-02 03:04 UTC] Disp: hello [添付: https://a/b.png]\n[----] fallback: \n[2026-01-02 03:00 UTC] 99: x"
        );
    }

    #[test]
    fn description_cases() {
        let s = TicketSettings {
            mode: "thread".into(),
            ..Default::default()
        };
        let text = settings_description(&s, None);
        assert!(text.contains("状態: **オフ**"));
        assert!(text.contains("設営タイプ: **プライベートスレッド**"));
        assert!(text.contains("チャンネルカテゴリ: 不要"));
        assert!(text.contains("自動削除: **無効**"));
    }
}
