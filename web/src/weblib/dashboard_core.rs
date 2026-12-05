//! ダッシュボードの純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/dashboard-core.ts。JSON 境界（番兵文字列）に
//! 加え、Discord 権限・ギルド正規化・設定セクション仕様（SETTING_SECTIONS）と
//! その検証/マージ（sanitizeSectionInput / validateSectionGuards /
//! mergeGuildSettings / applySectionValues 等）まで移植する。
//! セクション仕様のデータ表は原本 TS を評価して機械抽出した
//! dashboard_sections.json を埋め込み、転記ミスを排除している。
//!
//! Discord の ID（snowflake）は 64bit 整数で、JavaScript の Number では
//! 正確に表せない。そのため API との受け渡しでは、大きな整数を
//! "#int:<digits>" という番兵文字列で運び、送受信の境界
//! （parseJsonPreservingInts / stringifyWithInts）でだけ生の JSON 数値に変換する。

use serde_json::{Map, Number, Value};

pub const INT_TOKEN_PREFIX: &str = "#int:";

/// JS の Number.MAX_SAFE_INTEGER（2^53 - 1）。
const MAX_SAFE_INTEGER: u128 = 9_007_199_254_740_991;

pub fn int_token(digits: &str) -> String {
    format!("{INT_TOKEN_PREFIX}{digits}")
}

pub fn is_int_token(value: &Value) -> bool {
    match value {
        Value::String(s) => is_int_token_str(s),
        _ => false,
    }
}

fn is_int_token_str(s: &str) -> bool {
    s.strip_prefix(INT_TOKEN_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// 表示用に、番兵文字列・数値・文字列を ID の数字文字列へ寄せる。
/// 原本: unwrapId。
pub fn unwrap_id(value: &Value) -> String {
    if is_int_token(value) {
        return value.as_str().unwrap()[INT_TOKEN_PREFIX.len()..].to_string();
    }
    match value {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() {
                    // JS の String(Math.trunc(value))。
                    format!("{}", f.trunc() as i128)
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        }
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- JSON 境界

/// JSON テキストを読み、安全範囲を超える整数リテラルを番兵文字列にして返す。
/// 原本: parseJsonPreservingInts（手書きパーサをそのまま再現する）。
pub fn parse_json_preserving_ints(text: &str) -> Result<Value, String> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!(
            "invalid JSON at {}: trailing characters",
            parser.pos
        ));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("invalid JSON at {}: {}", self.pos, message))
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        self.skip_ws();
        match self.peek() {
            None => self.fail("unexpected end"),
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b't') => {
                self.expect("true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.expect("false")?;
                Ok(Value::Bool(false))
            }
            Some(b'n') => {
                self.expect("null")?;
                Ok(Value::Null)
            }
            Some(_) => self.parse_number(),
        }
    }

    fn expect(&mut self, word: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(())
        } else {
            self.fail(&format!("expected {word}"))
        }
    }

    fn parse_object(&mut self) -> Result<Value, String> {
        let mut obj = Map::new();
        self.pos += 1;
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(obj));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return self.fail("expected :");
            }
            self.pos += 1;
            let value = self.parse_value()?;
            obj.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(obj));
                }
                _ => return self.fail("expected , or }"),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Value, String> {
        let mut arr = Vec::new();
        self.pos += 1;
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(arr));
                }
                _ => return self.fail("expected , or ]"),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return self.fail("expected string");
        }
        let start = self.pos;
        let mut end = self.pos + 1;
        while end < self.bytes.len() {
            match self.bytes[end] {
                b'\\' => end += 2,
                b'"' => break,
                _ => end += 1,
            }
        }
        if end >= self.bytes.len() {
            return self.fail("unterminated string");
        }
        let raw = &self.bytes[start..=end];
        self.pos = end + 1;
        let raw = std::str::from_utf8(raw).map_err(|_| "invalid utf8 in string".to_string())?;
        serde_json::from_str::<String>(raw).map_err(|e| e.to_string())
    }

    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        let mut i = self.pos;
        if self.bytes.get(i) == Some(&b'-') {
            i += 1;
        }
        let digits_start = i;
        while self.bytes.get(i).is_some_and(|b| b.is_ascii_digit()) {
            i += 1;
        }
        if i == digits_start {
            return self.fail("expected number");
        }
        if self.bytes.get(i) == Some(&b'.') {
            i += 1;
            while self.bytes.get(i).is_some_and(|b| b.is_ascii_digit()) {
                i += 1;
            }
        }
        if matches!(self.bytes.get(i), Some(b'e') | Some(b'E')) {
            i += 1;
            if matches!(self.bytes.get(i), Some(b'+') | Some(b'-')) {
                i += 1;
            }
            while self.bytes.get(i).is_some_and(|b| b.is_ascii_digit()) {
                i += 1;
            }
        }
        let literal =
            std::str::from_utf8(&self.bytes[start..i]).map_err(|_| "invalid number".to_string())?;
        self.pos = i;
        // 原本: /^\d+$/ のリテラル（符号なし整数）だけが番兵化の対象。
        // 安全範囲内なら数値、超えたら番兵文字列にする。
        if literal.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(v) = literal.parse::<u128>() {
                if v <= MAX_SAFE_INTEGER {
                    return Ok(Value::Number(Number::from(v as u64)));
                }
            }
            return Ok(Value::String(int_token(literal)));
        }
        let as_f64: f64 = literal.parse().map_err(|_| "invalid number".to_string())?;
        Ok(number_from_f64(as_f64))
    }
}

/// JS の Number 相当を serde_json の Number へ寄せる（整数値は整数として持つ）。
fn number_from_f64(v: f64) -> Value {
    if v.is_finite() && v.fract() == 0.0 && v.abs() <= MAX_SAFE_INTEGER as f64 {
        Value::Number(Number::from(v as i64))
    } else {
        Number::from_f64(v).map_or(Value::Null, Value::Number)
    }
}

/// 番兵文字列を生の JSON 数値として書き出す JSON 化。
/// 原本: stringifyWithInts。
pub fn stringify_with_ints(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, &mut out);
    out
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => out.push_str(&format_number(n)),
        Value::String(s) => {
            if is_int_token_str(s) {
                out.push_str(&s[INT_TOKEN_PREFIX.len()..]);
            } else {
                out.push_str(&serde_json::to_string(s).expect("文字列の JSON 化は失敗しない"));
            }
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            let mut first = true;
            for (k, v) in map {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str(&serde_json::to_string(k).expect("キーの JSON 化は失敗しない"));
                out.push(':');
                write_value(v, out);
            }
            out.push('}');
        }
    }
}

fn format_number(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        i.to_string()
    } else if let Some(u) = n.as_u64() {
        u.to_string()
    } else if n.as_f64().is_some() {
        // JS の String(number): 2.0 は "2" と出る。serde_json は "2.0" と
        // 出すので、末尾の ".0" だけ落として揃える。
        let raw = serde_json::to_string(&n).unwrap_or_else(|_| "null".to_string());
        raw.strip_suffix(".0").map(str::to_string).unwrap_or(raw)
    } else {
        "null".to_string()
    }
}

// ---------------------------------------------------------------- Discord CDN

/// ユーザーアバターのURL。ハッシュが無ければ ID から決まるデフォルトアバター。
/// 原本: userAvatarUrl。
pub fn user_avatar_url(user_id: &str, avatar_hash: Option<&str>) -> String {
    if let Some(hash) = avatar_hash.filter(|h| !h.is_empty()) {
        let ext = if hash.starts_with("a_") { "gif" } else { "png" };
        return format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.{ext}?size=64");
    }
    let index = user_id.parse::<u64>().map(|id| (id >> 22) % 6).unwrap_or(0);
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

/// ギルドアイコンのURL。ハッシュが無ければ None（呼び出し側で頭文字表示にする）。
/// 原本: guildIconUrl。
pub fn guild_icon_url(guild_id: &str, icon_hash: Option<&str>) -> Option<String> {
    let hash = icon_hash.filter(|h| !h.is_empty())?;
    let ext = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!(
        "https://cdn.discordapp.com/icons/{guild_id}/{hash}.{ext}?size=64"
    ))
}

// ---------------------------------------------------------------- Discord 権限

/// 原本: OAuthGuild。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OAuthGuild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub owner: bool,
    pub permissions: String,
}

const ADMINISTRATOR: i128 = 1 << 3; // 0x8
const MANAGE_GUILD: i128 = 1 << 5; // 0x20

/// Bot 内 has_manage_permission と同じ基準（管理者 または サーバーの管理）。
/// 原本: hasManageGuild（BigInt で解釈し、解釈できなければ false）。
pub fn has_manage_guild(permissions: &str) -> bool {
    // BigInt は前後の空白と符号を受理する。値そのものは i128 で足りる範囲が
    // 実用域だが、溢れる場合は下位ビットだけ桁ごとに拾って判定する。
    let trimmed = permissions.trim();
    if let Ok(bits) = trimmed.parse::<i128>() {
        return bits & ADMINISTRATOR != 0 || bits & MANAGE_GUILD != 0;
    }
    // 0x 形式の BigInt リテラル。
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let mut low: i128 = 0;
            for b in hex.bytes() {
                let digit = (b as char).to_digit(16).unwrap() as i128;
                low = (low * 16 + digit) & 0x3f;
            }
            return low & ADMINISTRATOR != 0 || low & MANAGE_GUILD != 0;
        }
        return false;
    }
    let digits = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut low: i128 = 0;
    for b in digits.bytes() {
        low = (low * 10 + (b - b'0') as i128) & 0x3f;
    }
    low & ADMINISTRATOR != 0 || low & MANAGE_GUILD != 0
}

/// 原本: manageableGuilds。
pub fn manageable_guilds(guilds: Vec<OAuthGuild>) -> Vec<OAuthGuild> {
    guilds
        .into_iter()
        .filter(|guild| guild.owner || has_manage_guild(&guild.permissions))
        .collect()
}

/// JS の Number.isSafeInteger 相当（整数かつ |v| <= 2^53-1）。
fn is_safe_integer_number(n: &Number) -> bool {
    if let Some(i) = n.as_i64() {
        return i.unsigned_abs() <= MAX_SAFE_INTEGER as u64;
    }
    if let Some(u) = n.as_u64() {
        return (u as u128) <= MAX_SAFE_INTEGER;
    }
    if let Some(f) = n.as_f64() {
        return f.is_finite() && f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64;
    }
    false
}

/// JS の String(Math.trunc(v))（有限数値用）。
fn trunc_number_to_string(n: &Number) -> Option<String> {
    if let Some(i) = n.as_i64() {
        return Some(i.to_string());
    }
    if let Some(u) = n.as_u64() {
        return Some(u.to_string());
    }
    let f = n.as_f64()?;
    if !f.is_finite() {
        return None;
    }
    Some(format!("{}", f.trunc() as i128))
}

/// Discord の partial guild 1件を OAuthGuild へ寄せる。想定形式でなければ None。
/// 原本: normalizeOAuthGuild。
pub fn normalize_oauth_guild(item: &Value) -> Option<OAuthGuild> {
    let guild = item.as_object()?;
    let id = match guild.get("id") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::Number(n)) if is_safe_integer_number(n) => trunc_number_to_string(n)?,
        _ => return None,
    };
    let name = guild.get("name")?.as_str()?.to_string();
    let permissions = (|| {
        if let Some(s) = guild.get("permissions_new").and_then(|v| v.as_str()) {
            return Some(s.to_string());
        }
        if let Some(s) = guild.get("permissions").and_then(|v| v.as_str()) {
            return Some(s.to_string());
        }
        guild
            .get("permissions")
            .and_then(|v| v.as_number())
            .and_then(trunc_number_to_string)
    })()?;
    Some(OAuthGuild {
        id,
        name,
        icon: guild
            .get("icon")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        owner: guild.get("owner") == Some(&Value::Bool(true)),
        permissions,
    })
}

// ---------------------------------------------------------------- 検証

/// 原本: isSnowflake（/^\d{17,20}$/）。
pub fn is_snowflake(value: &str) -> bool {
    (17..=20).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

/// JS の文字列長（UTF-16 コードユニット数）。maxLength 判定に使う。
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JS の Number() 変換の実用範囲再現（10進・16進・指数・Infinity）。
/// 解釈できなければ NaN 相当の None。
fn js_number(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return Some(0.0);
    }
    match s {
        "Infinity" | "+Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if rest.is_empty() {
                return None;
            }
            let mut value: f64 = 0.0;
            for c in rest.chars() {
                let digit = c.to_digit(radix)? as f64;
                value = value * radix as f64 + digit;
            }
            return Some(value);
        }
    }
    // Rust の f64 パースは JS とほぼ同じ文法（"1e3" / ".5" / "12." / 符号）。
    s.parse::<f64>().ok()
}

/// JSON 数値または文字列を JS の Number() 相当に変換する。
fn value_as_js_number(raw: &Value) -> Option<f64> {
    match raw {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => js_number(s),
        _ => None,
    }
}

/// JS の split(/[\s,]+/) 相当（空白とカンマで分割、空要素は残す）。
fn split_ws_comma(s: &str) -> Vec<String> {
    split_by(s, &[','], true)
}

/// JS の split(/[\s,、]+/) 相当。
fn split_ws_comma_list(s: &str) -> Vec<String> {
    split_by(s, &[',', '、'], true)
}

/// JS の split(/\n+/) 相当（連続改行は1区切りとして扱う）。
fn split_lines(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            parts.push(std::mem::take(&mut current));
            while chars.peek() == Some(&'\n') {
                chars.next();
            }
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
}

fn split_by(s: &str, extra: &[char], ws: bool) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_sep = false;
    for c in s.chars() {
        let is_sep = extra.contains(&c) || (ws && c.is_whitespace());
        if is_sep {
            if !in_sep {
                parts.push(std::mem::take(&mut current));
                in_sep = true;
            }
        } else {
            current.push(c);
            in_sep = false;
        }
    }
    parts.push(current);
    parts
}

// ---------------------------------------------------------------- セクション仕様

/// 原本: FieldType。JSON 表の type 文字列と対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Bool,
    Channel,
    Role,
    RoleList,
    Text,
    Number,
    Enum,
    EnumNumber,
    TextList,
    Preset,
    IdList,
    RateMap,
    BotRuleMap,
    Message,
    EmojiRoleMap,
    LevelRoleMap,
    ScheduleList,
}

impl FieldType {
    fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "bool" => Self::Bool,
            "channel" => Self::Channel,
            "role" => Self::Role,
            "role_list" => Self::RoleList,
            "text" => Self::Text,
            "number" => Self::Number,
            "enum" => Self::Enum,
            "enum_number" => Self::EnumNumber,
            "text_list" => Self::TextList,
            "preset" => Self::Preset,
            "id_list" => Self::IdList,
            "rate_map" => Self::RateMap,
            "bot_rule_map" => Self::BotRuleMap,
            "message" => Self::Message,
            "emoji_role_map" => Self::EmojiRoleMap,
            "level_role_map" => Self::LevelRoleMap,
            "schedule_list" => Self::ScheduleList,
            _ => return None,
        })
    }
}

/// 原本: FieldSpec。
#[derive(Debug, Clone, PartialEq)]
pub struct FieldSpec {
    pub name: String,
    pub label: String,
    pub field_type: FieldType,
    pub description: Option<String>,
    pub default: Option<Value>,
    pub multiline: bool,
    pub max_length: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub max_items: Option<usize>,
    pub options: Vec<Value>,
    pub preset_values: Map<String, Value>,
    pub item_max_length: Option<f64>,
    pub item_pattern: Option<String>,
    pub exclude_values: Vec<String>,
    pub channel_kind: Option<String>,
}

/// 原本: SectionGuard。
#[derive(Debug, Clone, PartialEq)]
pub struct SectionGuard {
    pub flag: String,
    pub needs: Vec<String>,
    pub needs_any: Vec<String>,
    pub message: String,
}

/// 原本: SectionSpec。
#[derive(Debug, Clone, PartialEq)]
pub struct SectionSpec {
    pub section: String,
    pub label: String,
    pub description: String,
    pub fields: Vec<FieldSpec>,
    pub guards: Vec<SectionGuard>,
    pub map_section: bool,
    pub external: Option<String>,
}

/// 原本: SectionCategory。
#[derive(Debug, Clone, PartialEq)]
pub struct SectionCategory {
    pub id: String,
    pub label: String,
    pub sections: Vec<String>,
}

const SECTIONS_JSON: &str = include_str!("dashboard_sections.json");

fn parse_field_spec(raw: &Map<String, Value>) -> Option<FieldSpec> {
    let get_str = |key: &str| raw.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let get_num = |key: &str| raw.get(key).and_then(|v| v.as_f64());
    Some(FieldSpec {
        name: get_str("name")?,
        label: get_str("label")?,
        field_type: FieldType::from_str(get_str("type")?.as_str())?,
        description: get_str("description"),
        default: raw.get("default").cloned(),
        multiline: raw.get("multiline") == Some(&Value::Bool(true)),
        max_length: get_num("maxLength"),
        min: get_num("min"),
        max: get_num("max"),
        max_items: get_num("maxItems").map(|n| n as usize),
        options: raw
            .get("options")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|o| o.get("value").cloned()).collect())
            .unwrap_or_default(),
        preset_values: raw
            .get("presetValues")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default(),
        item_max_length: get_num("itemMaxLength"),
        item_pattern: get_str("itemPattern"),
        exclude_values: raw
            .get("excludeValues")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        channel_kind: get_str("channelKind"),
    })
}

fn parse_section_spec(raw: &Map<String, Value>) -> Option<SectionSpec> {
    let get_str = |key: &str| raw.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let fields = raw
        .get("fields")
        .and_then(|v| v.as_array())?
        .iter()
        .filter_map(|f| parse_field_spec(f.as_object()?))
        .collect();
    let str_list = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let guards = raw
        .get("guards")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| {
                    let g = g.as_object()?;
                    Some(SectionGuard {
                        flag: g.get("flag")?.as_str()?.to_string(),
                        needs: str_list(g.get("needs")),
                        needs_any: str_list(g.get("needsAny")),
                        message: g.get("message")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(SectionSpec {
        section: get_str("section")?,
        label: get_str("label")?,
        description: get_str("description")?,
        fields,
        guards,
        map_section: raw.get("mapSection") == Some(&Value::Bool(true)),
        external: get_str("external"),
    })
}

fn sections_data() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(SECTIONS_JSON).expect("dashboard_sections.json は機械抽出済み")
    })
}

/// 原本: SETTING_SECTIONS（全28件）。
pub fn setting_sections() -> Vec<SectionSpec> {
    sections_data()["sections"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|s| parse_section_spec(s.as_object()?))
                .collect()
        })
        .unwrap_or_default()
}

/// 原本: SECTION_CATEGORIES。
pub fn section_categories() -> Vec<SectionCategory> {
    sections_data()["categories"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let c = c.as_object()?;
                    Some(SectionCategory {
                        id: c.get("id")?.as_str()?.to_string(),
                        label: c.get("label")?.as_str()?.to_string(),
                        sections: c
                            .get("sections")
                            .and_then(|v| v.as_array())
                            .map(|a| {
                                a.iter()
                                    .filter_map(|v| v.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 原本: sectionSpec。
pub fn section_spec(section: &str) -> Option<SectionSpec> {
    setting_sections()
        .into_iter()
        .find(|spec| spec.section == section)
}

/// セクション定義の生 JSON（options の label 等、型付き表現で落ちる情報を
/// 含む完全な形）。設定フォームの描画と WASM への受け渡しに使う。
pub fn section_spec_json(section: &str) -> Option<Value> {
    sections_data()["sections"]
        .as_array()?
        .iter()
        .find(|spec| spec.get("section").and_then(|v| v.as_str()) == Some(section))
        .cloned()
}

/// 原本: categoryOf。
pub fn category_of(section: &str) -> Option<SectionCategory> {
    section_categories()
        .into_iter()
        .find(|category| category.sections.iter().any(|s| s == section))
}

/// 原本: primaryToggleField。
pub fn primary_toggle_field(spec: &SectionSpec) -> Option<&FieldSpec> {
    spec.fields.iter().find(|field| {
        field.field_type == FieldType::Bool
            && (field.name == "enabled"
                || field.name == "notifications_enabled"
                || field.name == "welcome_enabled")
    })
}

fn is_empty_setting_value(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Array(arr)) => arr.is_empty(),
        _ => false,
    }
}

/// 概要ページ用の「有効なモジュール」判定。原本: moduleEnabled。
pub fn module_enabled(spec: &SectionSpec, raw: Option<&Value>) -> bool {
    let empty = Map::new();
    let values = match raw {
        Some(v) if v.is_object() => v.as_object().unwrap(),
        _ => &empty,
    };
    if spec.external.as_deref() == Some("bump_rta") {
        return values.get("notifications_enabled") != Some(&Value::Bool(false));
    }
    if let Some(toggle) = primary_toggle_field(spec) {
        if spec.section == "assist_welcome" {
            return values.get("welcome_enabled") == Some(&Value::Bool(true))
                || values.get("goodbye_enabled") == Some(&Value::Bool(true));
        }
        return values.get(&toggle.name) == Some(&Value::Bool(true));
    }
    match spec.section.as_str() {
        "vc_auto_start" => ["tts", "transcription", "music", "global_vc"]
            .iter()
            .any(|key| values.get(*key) == Some(&Value::Bool(true))),
        "globalchat" => ["ng_words", "blocked_users", "blocked_guilds"]
            .iter()
            .any(|key| {
                values
                    .get(*key)
                    .and_then(|v| v.as_array())
                    .is_some_and(|a| !a.is_empty())
            }),
        "command_control" => values
            .get("mode")
            .and_then(|v| v.as_str())
            .is_some_and(|mode| mode != "off"),
        "bot_control" => !values.is_empty(),
        _ => spec.fields.iter().any(|field| {
            let value = values.get(&field.name);
            match value {
                None | Some(Value::Null) | Some(Value::Bool(false)) => false,
                Some(Value::String(s)) => !s.is_empty(),
                Some(Value::Array(arr)) => !arr.is_empty(),
                Some(Value::Object(map)) => !map.is_empty(),
                _ => true,
            }
        }),
    }
}

// ---------------------------------------------------------------- 対応表パース

const RATE_MAX_COUNT: f64 = 1000.0;
const RATE_MIN_WINDOW_SECONDS: f64 = 60.0;
const RATE_MAX_WINDOW_SECONDS: f64 = 604800.0;
const COMMAND_CONTROL_SELF_ACTION: &str = "support:bot_fixer";
/// AGO BOT 自身のアプリケーションID（他ボット制限の対象にできない）。
const OWN_BOT_ID: &str = "1476636487784337428";
const BOT_RULE_MAX_ENTRIES: usize = 50;
const EMOJI_ROLE_MAX: usize = 25;
const LEVEL_ROLE_MAX: usize = 10;
const SCHEDULE_MAX: usize = 10;

/// 原本の ACTION_ID_PATTERN（^[a-z0-9_]+:[a-z0-9_]+(:[a-z0-9_]+)?$）。
pub fn is_action_id(value: &str) -> bool {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

fn parse_rate_parts(count_raw: &str, window_raw: &str) -> Option<(i64, i64)> {
    let count = js_number(count_raw)?;
    let window = js_number(window_raw)?;
    if count.fract() != 0.0 || window.fract() != 0.0 {
        return None;
    }
    if !(1.0..=RATE_MAX_COUNT).contains(&count) {
        return None;
    }
    if !(RATE_MIN_WINDOW_SECONDS..=RATE_MAX_WINDOW_SECONDS).contains(&window) {
        return None;
    }
    Some((count as i64, window as i64))
}

fn rate_value(count: i64, window_seconds: i64) -> Value {
    serde_json::json!({ "count": count, "window_seconds": window_seconds })
}

/// レート制限の対応表を検証・変換する。原本: parseRateMap。
/// 空なら Ok(None)（= レート制限なし）。
pub fn parse_rate_map(raw: &Value) -> Result<Option<Value>, Vec<String>> {
    let mut result = Map::new();
    let mut errors: Vec<String> = Vec::new();
    match raw {
        Value::String(s) => {
            for line in split_lines(s) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let parts: Vec<String> = split_ws_comma(trimmed)
                    .into_iter()
                    .filter(|p| !p.is_empty())
                    .collect();
                if parts.len() != 3 {
                    errors.push(format!(
                        "書式が正しくありません（アクションID 回数 期間（秒））: {trimmed}"
                    ));
                    continue;
                }
                let (action_id, count_raw, window_raw) = (&parts[0], &parts[1], &parts[2]);
                if !is_action_id(action_id) {
                    errors.push(format!("アクションIDの形式が正しくありません: {action_id}"));
                    continue;
                }
                if action_id == COMMAND_CONTROL_SELF_ACTION {
                    continue;
                }
                match parse_rate_parts(count_raw, window_raw) {
                    Some((count, window)) => {
                        result.insert(action_id.clone(), rate_value(count, window));
                    }
                    None => errors.push(format!(
                        "回数は1〜{RATE_MAX_COUNT:.0}、期間は{RATE_MIN_WINDOW_SECONDS:.0}〜{RATE_MAX_WINDOW_SECONDS:.0}秒で入力してください: {action_id}"
                    )),
                }
            }
        }
        Value::Object(map) => {
            for (action_id, rule) in map {
                if !is_action_id(action_id) {
                    errors.push(format!("アクションIDの形式が正しくありません: {action_id}"));
                    continue;
                }
                if action_id == COMMAND_CONTROL_SELF_ACTION {
                    continue;
                }
                let Some(rule) = rule.as_object() else {
                    errors.push(format!("レートの形式が正しくありません: {action_id}"));
                    continue;
                };
                let count_raw = js_display_string(rule.get("count"));
                let window_raw = js_display_string(rule.get("window_seconds"));
                match (count_raw, window_raw).map2(|c, w| parse_rate_parts(&c, &w)) {
                    Some(Some((count, window))) => {
                        result.insert(action_id.clone(), rate_value(count, window));
                    }
                    _ => errors.push(format!("回数・期間の範囲が正しくありません: {action_id}")),
                }
            }
        }
        Value::Null => {}
        _ => return Err(vec!["形式が正しくありません".to_string()]),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(if result.is_empty() {
        None
    } else {
        Some(Value::Object(result))
    })
}

/// JS の String(v)（数値・文字列・真値の表示化）。parse 系の入力寄せに使う。
fn js_display_string(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(format_number(n)),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

trait Map2<A, B> {
    fn map2<C>(self, f: impl Fn(A, B) -> C) -> Option<C>;
}

impl<A, B> Map2<A, B> for (Option<A>, Option<B>) {
    fn map2<C>(self, f: impl Fn(A, B) -> C) -> Option<C> {
        match self {
            (Some(a), Some(b)) => Some(f(a, b)),
            _ => None,
        }
    }
}

/// 他ボット制限（bot_control セクション全体）の対応表を検証・変換する。
/// 原本: parseBotRuleMap。空なら Ok(None)（= セクション削除）。
pub fn parse_bot_rule_map(raw: &Value) -> Result<Option<Value>, Vec<String>> {
    let mut result = Map::new();
    let mut errors: Vec<String> = Vec::new();

    fn add_entry(
        result: &mut Map<String, Value>,
        errors: &mut Vec<String>,
        bot_id: &str,
        channel_ids: &[String],
        rate: Option<(i64, i64)>,
    ) {
        if !is_snowflake(bot_id) {
            errors.push(format!("ボットIDの形式が正しくありません: {bot_id}"));
            return;
        }
        if bot_id == OWN_BOT_ID {
            errors.push("AGO BOT 自身は対象にできません".to_string());
            return;
        }
        if result.contains_key(bot_id) {
            errors.push(format!("ボットIDが重複しています: {bot_id}"));
            return;
        }
        let mut channels: Vec<String> = Vec::new();
        for channel_id in channel_ids {
            if !is_snowflake(channel_id) {
                errors.push(format!(
                    "チャンネルIDの形式が正しくありません: {channel_id}"
                ));
                return;
            }
            if !channels.iter().any(|c| c == channel_id) {
                channels.push(channel_id.clone());
            }
        }
        if channels.is_empty() {
            errors.push(format!("許可チャンネルが1つ以上必要です: {bot_id}"));
            return;
        }
        result.insert(
            bot_id.to_string(),
            serde_json::json!({
                "allowed_channel_ids": channels.iter().map(|c| int_token(c)).collect::<Vec<_>>(),
                "rate": rate.map(|(count, window)| rate_value(count, window)),
            }),
        );
    }

    match raw {
        Value::String(s) => {
            for line in split_lines(s) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let parts: Vec<&str> = trimmed
                    .split(|c: char| c.is_whitespace())
                    .filter(|p| !p.is_empty())
                    .collect();
                if parts.len() != 2 && parts.len() != 4 {
                    errors.push(format!(
                        "書式が正しくありません（ボットID 許可チャンネルID [回数 期間（秒）]）: {trimmed}"
                    ));
                    continue;
                }
                let mut rate = None;
                if parts.len() == 4 {
                    match parse_rate_parts(parts[2], parts[3]) {
                        Some(parsed) => rate = Some(parsed),
                        None => {
                            errors.push(format!(
                                "回数は1〜{RATE_MAX_COUNT:.0}、期間は{RATE_MIN_WINDOW_SECONDS:.0}〜{RATE_MAX_WINDOW_SECONDS:.0}秒で入力してください: {}",
                                parts[0]
                            ));
                            continue;
                        }
                    }
                }
                let channels: Vec<String> = parts[1].split(',').map(str::to_string).collect();
                add_entry(&mut result, &mut errors, parts[0], &channels, rate);
            }
        }
        Value::Object(map) => {
            for (bot_id, entry) in map {
                let Some(entry) = entry.as_object() else {
                    errors.push(format!("形式が正しくありません: {bot_id}"));
                    continue;
                };
                let channel_ids: Vec<String> = entry
                    .get("allowed_channel_ids")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(unwrap_id)
                            .filter(|id| !id.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut rate = None;
                let mut rate_failed = false;
                if let Some(rate_raw) = entry.get("rate") {
                    if !rate_raw.is_null() {
                        if let Some(rate_obj) = rate_raw.as_object() {
                            let count_raw = js_display_string(rate_obj.get("count"));
                            let window_raw = js_display_string(rate_obj.get("window_seconds"));
                            match (count_raw, window_raw).map2(|c, w| parse_rate_parts(&c, &w)) {
                                Some(Some(parsed)) => rate = Some(parsed),
                                _ => rate_failed = true,
                            }
                        } else {
                            rate_failed = true;
                        }
                    }
                }
                if rate_failed {
                    errors.push(format!("レートの形式が正しくありません: {bot_id}"));
                    continue;
                }
                add_entry(&mut result, &mut errors, bot_id, &channel_ids, rate);
            }
        }
        Value::Null => {}
        _ => return Err(vec!["形式が正しくありません".to_string()]),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if result.len() > BOT_RULE_MAX_ENTRIES {
        return Err(vec![format!("最大 {BOT_RULE_MAX_ENTRIES} 件までです")]);
    }
    Ok(if result.is_empty() {
        None
    } else {
        Some(Value::Object(result))
    })
}

/// 絵文字→ロールID 対応表のパース共通部（原本 parseEmojiRoleMap の add）。
fn parse_kv_map(
    raw: &Value,
    max_entries: usize,
    format_hint: &str,
    mut add: impl FnMut(&str, &str, &mut Map<String, Value>, &mut Vec<String>),
) -> Result<Option<Value>, Vec<String>> {
    let mut result = Map::new();
    let mut errors: Vec<String> = Vec::new();
    match raw {
        Value::String(s) => {
            for token in s.split(['\n', ',']) {
                let trimmed = token.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let sep = if trimmed.contains('=') {
                    '='
                } else if trimmed.contains(':') {
                    ':'
                } else {
                    errors.push(format!("{format_hint}: {trimmed}"));
                    continue;
                };
                let at = trimmed.find(sep).unwrap();
                add(
                    &trimmed[..at],
                    &trimmed[at + sep.len_utf8()..],
                    &mut result,
                    &mut errors,
                );
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                let value_str = unwrap_id(value);
                add(key, &value_str, &mut result, &mut errors);
            }
        }
        Value::Null => {}
        _ => return Err(vec!["形式が正しくありません".to_string()]),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if result.len() > max_entries {
        return Err(vec![format!("最大 {max_entries} 件までです")]);
    }
    Ok(if result.is_empty() {
        None
    } else {
        Some(Value::Object(result))
    })
}

/// リアクションロールの対応表（絵文字→ロールID）を検証・変換する。
/// 原本: parseEmojiRoleMap。
pub fn parse_emoji_role_map(raw: &Value) -> Result<Option<Value>, Vec<String>> {
    parse_kv_map(
        raw,
        EMOJI_ROLE_MAX,
        "「絵文字=ロールID」の形式で入力してください",
        |emoji_raw, role_raw, result, errors| {
            let emoji = emoji_raw.trim();
            let role_id = role_raw.trim();
            if emoji.is_empty() {
                errors.push("絵文字が空です".to_string());
                return;
            }
            if utf16_len(emoji) > 100 || emoji.contains(INT_TOKEN_PREFIX) {
                errors.push(format!("絵文字が不正です: {emoji}"));
                return;
            }
            if !is_snowflake(role_id) {
                errors.push(format!("ロールIDの形式が正しくありません: {role_id}"));
                return;
            }
            result.insert(emoji.to_string(), Value::String(int_token(role_id)));
        },
    )
}

/// レベル報酬の対応表（レベル→ロールID）を検証・変換する。
/// 原本: parseLevelRoleMap（キーはレベル昇順に整列）。
pub fn parse_level_role_map(raw: &Value) -> Result<Option<Value>, Vec<String>> {
    let parsed = parse_kv_map(
        raw,
        usize::MAX,
        "「レベル=ロールID」の形式で入力してください",
        |level_raw, role_raw, result, errors| {
            let level_text = level_raw.trim();
            let level = js_number(level_text).filter(|n| n.fract() == 0.0);
            let role_id = role_raw.trim();
            let Some(level) = level.filter(|n| (2.0..=1000.0).contains(n)) else {
                errors.push(format!(
                    "レベルは2〜1000の整数で入力してください: {level_raw}"
                ));
                return;
            };
            if !is_snowflake(role_id) {
                errors.push(format!("ロールIDの形式が正しくありません: {role_id}"));
                return;
            }
            result.insert(
                format!("{}", level as i64),
                Value::String(int_token(role_id)),
            );
        },
    )?;
    match parsed {
        None => Ok(None),
        Some(Value::Object(map)) => {
            if map.len() > LEVEL_ROLE_MAX {
                return Err(vec![format!("最大 {LEVEL_ROLE_MAX} 件までです")]);
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by_key(|k| k.parse::<i64>().unwrap_or(0));
            let mut sorted = Map::new();
            for key in keys {
                sorted.insert(key.clone(), map[key].clone());
            }
            Ok(Some(Value::Object(sorted)))
        }
        other => Ok(other),
    }
}

/// 原本: ScheduleEntry。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleEntry {
    pub time: String,
    pub message: String,
}

/// HH:MM 検証（原本 SCHEDULE_TIME = /^([01]?\d|2[0-3]):([0-5]\d)$/）。
/// 戻り値はゼロ埋め済みの "HH:MM"。
fn normalize_schedule_time(raw: &str) -> Option<String> {
    let (h, m) = raw.trim().split_once(':')?;
    let hour_ok = (h.len() == 1 && h.bytes().all(|b| b.is_ascii_digit()))
        || (h.len() == 2
            && h.bytes().all(|b| b.is_ascii_digit())
            && (h.starts_with(['0', '1']) || h.starts_with("2") && h.as_bytes()[1] <= b'3'));
    if !hour_ok {
        return None;
    }
    if m.len() != 2 || !m.bytes().all(|b| b.is_ascii_digit()) || m.as_bytes()[0] > b'5' {
        return None;
    }
    Some(format!("{:0>2}:{m}", h))
}

/// タイマー告知スケジュールを検証・変換する。原本: parseScheduleList。
pub fn parse_schedule_list(raw: &Value) -> Result<Option<Vec<ScheduleEntry>>, Vec<String>> {
    let mut result: Vec<ScheduleEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    fn add(
        result: &mut Vec<ScheduleEntry>,
        errors: &mut Vec<String>,
        time_raw: &str,
        message_raw: &str,
    ) {
        let Some(time) = normalize_schedule_time(time_raw) else {
            errors.push(format!("時刻は HH:MM で入力してください: {time_raw}"));
            return;
        };
        let message = message_raw.trim();
        if message.is_empty() {
            errors.push(format!("メッセージが空です: {time_raw}"));
            return;
        }
        if utf16_len(message) > 1500 {
            errors.push(format!("メッセージは1500文字までです: {time_raw}"));
            return;
        }
        if message.contains(INT_TOKEN_PREFIX) {
            errors.push(format!("使えない文字列が含まれています: {time_raw}"));
            return;
        }
        result.push(ScheduleEntry {
            time,
            message: message.to_string(),
        });
    }
    match raw {
        Value::String(s) => {
            for line in split_lines(s) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Some(at) = trimmed.find(|c: char| c.is_whitespace()) else {
                    errors.push(format!(
                        "「HH:MM メッセージ」の形式で入力してください: {trimmed}"
                    ));
                    continue;
                };
                add(&mut result, &mut errors, &trimmed[..at], &trimmed[at..]);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                let Some(entry) = item.as_object() else {
                    errors.push("形式が正しくありません".to_string());
                    continue;
                };
                let time = entry.get("time").and_then(|v| v.as_str()).unwrap_or("");
                let message = entry.get("message").and_then(|v| v.as_str()).unwrap_or("");
                add(&mut result, &mut errors, time, message);
            }
        }
        Value::Null => {}
        _ => return Err(vec!["形式が正しくありません".to_string()]),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if result.len() > SCHEDULE_MAX {
        return Err(vec![format!("最大 {SCHEDULE_MAX} 件までです")]);
    }
    Ok(if result.is_empty() {
        None
    } else {
        Some(result)
    })
}

/// 新しいスケジュール一覧に、既存エントリの id / last_sent を引き継ぐ。
/// 原本: reconcileSchedules。
pub fn reconcile_schedules(
    entries: &[ScheduleEntry],
    existing_raw: Option<&Value>,
    mut gen_id: impl FnMut() -> String,
) -> Vec<Value> {
    let empty: Vec<Value> = Vec::new();
    let existing = existing_raw.and_then(|v| v.as_array()).unwrap_or(&empty);
    let pool: Vec<&Map<String, Value>> = existing
        .iter()
        .filter_map(|item| {
            let entry = item.as_object()?;
            if entry.get("time").and_then(|v| v.as_str()).is_some()
                && entry.get("message").and_then(|v| v.as_str()).is_some()
                && entry.get("id").and_then(|v| v.as_str()).is_some()
            {
                Some(entry)
            } else {
                None
            }
        })
        .collect();
    let mut used: Vec<bool> = vec![false; pool.len()];
    entries
        .iter()
        .map(|entry| {
            let found = pool.iter().enumerate().find(|(index, old)| {
                !used[*index]
                    && old.get("time").and_then(|v| v.as_str()) == Some(entry.time.as_str())
                    && old.get("message").and_then(|v| v.as_str()) == Some(entry.message.as_str())
            });
            if let Some((index, old)) = found {
                used[index] = true;
                let mut obj = Map::new();
                obj.insert(
                    "id".to_string(),
                    old.get("id").cloned().unwrap_or(Value::Null),
                );
                obj.insert("time".to_string(), Value::String(entry.time.clone()));
                obj.insert("message".to_string(), Value::String(entry.message.clone()));
                if let Some(last_sent) = old
                    .get("last_sent")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                {
                    obj.insert(
                        "last_sent".to_string(),
                        Value::String(last_sent.to_string()),
                    );
                }
                Value::Object(obj)
            } else {
                serde_json::json!({
                    "id": gen_id(),
                    "time": entry.time,
                    "message": entry.message,
                })
            }
        })
        .collect()
}

fn normalized_mappings(value: Option<&Value>) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = match value {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(emoji, role_id)| (emoji.clone(), unwrap_id(role_id)))
            .collect(),
        _ => Vec::new(),
    };
    pairs.sort();
    pairs
}

/// リアクションロールの連動リセットを Discord パネルと同じ意味で適用する。
/// 原本: applyReactionRolesCoupling。
pub fn apply_reaction_roles_coupling(
    values: &Map<String, Value>,
    existing_section: Option<&Value>,
) -> Map<String, Value> {
    let empty = Map::new();
    let stored = match existing_section {
        Some(v) if v.is_object() => v.as_object().unwrap(),
        _ => &empty,
    };
    let mut result = values.clone();
    let channel_changed = result.contains_key("channel_id")
        && unwrap_id(result.get("channel_id").unwrap_or(&Value::Null))
            != unwrap_id(stored.get("channel_id").unwrap_or(&Value::Null));
    if channel_changed {
        if unwrap_id(result.get("message_id").unwrap_or(&Value::Null))
            == unwrap_id(stored.get("message_id").unwrap_or(&Value::Null))
        {
            result.insert("message_id".to_string(), Value::Null);
            result.insert("mappings".to_string(), Value::Null);
        }
        return result;
    }
    let message_changed = result.contains_key("message_id")
        && unwrap_id(result.get("message_id").unwrap_or(&Value::Null))
            != unwrap_id(stored.get("message_id").unwrap_or(&Value::Null));
    if message_changed {
        let same_mappings = normalized_mappings(result.get("mappings"))
            == normalized_mappings(stored.get("mappings"));
        if same_mappings {
            result.insert("mappings".to_string(), Value::Null);
        }
    }
    result
}

// ---------------------------------------------------------------- 入力検証とマージ

/// 原本: SanitizeResult。
pub enum SanitizeResult {
    Ok(Map<String, Value>),
    Err(Vec<String>),
}

/// クライアントから来た1セクション分の入力を、Bot の保存形式へ検証・変換する。
/// 原本: sanitizeSectionInput。
pub fn sanitize_section_input(spec: &SectionSpec, input: &Value) -> SanitizeResult {
    let Some(record) = input.as_object() else {
        return SanitizeResult::Err(vec!["入力の形式が正しくありません".to_string()]);
    };
    let allowed: std::collections::HashSet<&str> =
        spec.fields.iter().map(|f| f.name.as_str()).collect();
    for key in record.keys() {
        if !allowed.contains(key.as_str()) {
            return SanitizeResult::Err(vec![format!("扱えない項目です: {key}")]);
        }
    }

    let mut errors: Vec<String> = Vec::new();
    let mut values = Map::new();

    for field in &spec.fields {
        let Some(raw) = record.get(&field.name) else {
            continue;
        };
        let label = &field.label;
        match field.field_type {
            FieldType::Bool => {
                if let Some(b) = raw.as_bool() {
                    values.insert(field.name.clone(), Value::Bool(b));
                } else {
                    errors.push(format!("{label}: オン/オフの値が必要です"));
                }
            }
            FieldType::Channel | FieldType::Role | FieldType::Message => {
                let Some(s) = raw.as_str() else {
                    errors.push(format!("{label}: IDは文字列で入力してください"));
                    continue;
                };
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    values.insert(field.name.clone(), Value::Null);
                } else if !is_snowflake(trimmed) {
                    errors.push(format!(
                        "{label}: DiscordのID（17〜20桁の数字）で入力してください"
                    ));
                } else {
                    values.insert(field.name.clone(), Value::String(int_token(trimmed)));
                }
            }
            FieldType::RoleList => {
                // 文字列入力は分割してから同じ検証にかける。
                let items: Option<Vec<Value>> = match raw {
                    Value::Array(arr) => Some(arr.clone()),
                    Value::String(s) => Some(
                        split_ws_comma(s)
                            .iter()
                            .map(|s| Value::String(s.clone()))
                            .collect(),
                    ),
                    _ => None,
                };
                let Some(items) = items else {
                    errors.push(format!("{label}: ロールIDの一覧が必要です"));
                    continue;
                };
                let mut ids: Vec<String> = Vec::new();
                let mut failed = false;
                for item in &items {
                    let Some(s) = item.as_str() else {
                        errors.push(format!("{label}: ロールIDは文字列で入力してください"));
                        failed = true;
                        break;
                    };
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !is_snowflake(trimmed) {
                        errors.push(format!(
                            "{label}: DiscordのID（17〜20桁の数字）で入力してください: {trimmed}"
                        ));
                        failed = true;
                        break;
                    }
                    if !ids.iter().any(|id| id == trimmed) {
                        ids.push(trimmed.to_string());
                    }
                }
                if failed {
                    continue;
                }
                let max_items = field.max_items.unwrap_or(25);
                if ids.len() > max_items {
                    errors.push(format!("{label}: 最大 {max_items} 件までです"));
                    continue;
                }
                values.insert(
                    field.name.clone(),
                    if ids.is_empty() {
                        Value::Null
                    } else {
                        Value::Array(ids.iter().map(|id| Value::String(int_token(id))).collect())
                    },
                );
            }
            FieldType::Text => {
                let Some(s) = raw.as_str() else {
                    errors.push(format!("{label}: 文字列で入力してください"));
                    continue;
                };
                if s.contains(INT_TOKEN_PREFIX) {
                    errors.push(format!("{label}: 使えない文字列が含まれています"));
                    continue;
                }
                let max_length = field.max_length.unwrap_or(2000.0);
                if utf16_len(s) as f64 > max_length {
                    errors.push(format!("{label}: {max_length:.0}文字までです"));
                    continue;
                }
                values.insert(
                    field.name.clone(),
                    if s.is_empty() {
                        Value::Null
                    } else {
                        Value::String(s.to_string())
                    },
                );
            }
            FieldType::Number => {
                let num = value_as_js_number(raw);
                match num {
                    Some(n) if n.is_finite() && n.fract() == 0.0 => {
                        if let Some(min) = field.min {
                            if n < min {
                                errors.push(format!("{label}: {min:.0} 以上で入力してください"));
                                continue;
                            }
                        }
                        if let Some(max) = field.max {
                            if n > max {
                                errors.push(format!("{label}: {max:.0} 以下で入力してください"));
                                continue;
                            }
                        }
                        values.insert(field.name.clone(), number_from_f64(n));
                    }
                    _ => errors.push(format!("{label}: 整数で入力してください")),
                }
            }
            FieldType::Enum => {
                let ok = raw.as_str().is_some_and(|s| {
                    field
                        .options
                        .iter()
                        .any(|option| option.as_str() == Some(s))
                });
                if ok {
                    values.insert(field.name.clone(), raw.clone());
                } else {
                    errors.push(format!("{label}: 選択肢から選んでください"));
                }
            }
            FieldType::EnumNumber => {
                let num = value_as_js_number(raw);
                let ok = num.is_some_and(|n| {
                    n.is_finite()
                        && field
                            .options
                            .iter()
                            .any(|option| option.as_f64() == Some(n))
                });
                match num.filter(|_| ok) {
                    Some(n) => {
                        values.insert(field.name.clone(), number_from_f64(n));
                    }
                    None => errors.push(format!("{label}: 選択肢から選んでください")),
                }
            }
            FieldType::TextList => {
                let items: Option<Vec<Value>> = match raw {
                    Value::Array(arr) => Some(arr.clone()),
                    Value::String(s) => Some(
                        split_ws_comma_list(s)
                            .iter()
                            .map(|s| Value::String(s.clone()))
                            .collect(),
                    ),
                    _ => None,
                };
                let Some(items) = items else {
                    errors.push(format!("{label}: 一覧が必要です"));
                    continue;
                };
                let item_max = field.item_max_length.unwrap_or(100.0);
                let excluded: std::collections::HashSet<&str> =
                    field.exclude_values.iter().map(String::as_str).collect();
                let mut cleaned: Vec<String> = Vec::new();
                let mut failed = false;
                for item in &items {
                    let Some(s) = item.as_str() else {
                        errors.push(format!("{label}: 文字列で入力してください"));
                        failed = true;
                        break;
                    };
                    let trimmed = s.trim();
                    if trimmed.is_empty() || excluded.contains(trimmed) {
                        continue;
                    }
                    if utf16_len(trimmed) as f64 > item_max {
                        errors.push(format!("{label}: 1件は{item_max:.0}文字までです"));
                        failed = true;
                        break;
                    }
                    if trimmed.contains(INT_TOKEN_PREFIX) {
                        errors.push(format!("{label}: 使えない文字列が含まれています"));
                        failed = true;
                        break;
                    }
                    if let Some(pattern) = &field.item_pattern {
                        if !matches_item_pattern(pattern, trimmed) {
                            errors.push(format!("{label}: 形式が正しくありません: {trimmed}"));
                            failed = true;
                            break;
                        }
                    }
                    if !cleaned.iter().any(|c| c == trimmed) {
                        cleaned.push(trimmed.to_string());
                    }
                }
                if failed {
                    continue;
                }
                let max_items = field.max_items.unwrap_or(10);
                if cleaned.len() > max_items {
                    errors.push(format!("{label}: 最大 {max_items} 件までです"));
                    continue;
                }
                values.insert(
                    field.name.clone(),
                    if cleaned.is_empty() {
                        Value::Null
                    } else {
                        Value::Array(cleaned.iter().map(|c| Value::String(c.clone())).collect())
                    },
                );
            }
            FieldType::IdList => {
                let items: Option<Vec<Value>> = match raw {
                    Value::Array(arr) => Some(arr.clone()),
                    Value::String(s) => Some(
                        split_ws_comma(s)
                            .iter()
                            .map(|s| Value::String(s.clone()))
                            .collect(),
                    ),
                    _ => None,
                };
                let Some(items) = items else {
                    errors.push(format!("{label}: IDの一覧が必要です"));
                    continue;
                };
                let mut ids: Vec<String> = Vec::new();
                let mut failed = false;
                for item in &items {
                    let Some(s) = item.as_str() else {
                        errors.push(format!("{label}: IDは文字列で入力してください"));
                        failed = true;
                        break;
                    };
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !is_snowflake(trimmed) {
                        errors.push(format!(
                            "{label}: DiscordのID（17〜20桁の数字）で入力してください: {trimmed}"
                        ));
                        failed = true;
                        break;
                    }
                    if !ids.iter().any(|id| id == trimmed) {
                        ids.push(trimmed.to_string());
                    }
                }
                if failed {
                    continue;
                }
                let max_items = field.max_items.unwrap_or(25);
                if ids.len() > max_items {
                    errors.push(format!("{label}: 最大 {max_items} 件までです"));
                    continue;
                }
                values.insert(
                    field.name.clone(),
                    if ids.is_empty() {
                        Value::Null
                    } else {
                        Value::Array(ids.iter().map(|id| Value::String(int_token(id))).collect())
                    },
                );
            }
            FieldType::RateMap => match parse_rate_map(raw) {
                Ok(value) => {
                    values.insert(field.name.clone(), value.unwrap_or(Value::Null));
                }
                Err(errs) => errors.extend(errs.iter().map(|e| format!("{label}: {e}"))),
            },
            FieldType::BotRuleMap => match parse_bot_rule_map(raw) {
                Ok(value) => {
                    values.insert(field.name.clone(), value.unwrap_or(Value::Null));
                }
                Err(errs) => errors.extend(errs.iter().map(|e| format!("{label}: {e}"))),
            },
            FieldType::EmojiRoleMap => match parse_emoji_role_map(raw) {
                Ok(value) => {
                    values.insert(field.name.clone(), value.unwrap_or(Value::Null));
                }
                Err(errs) => errors.extend(errs.iter().map(|e| format!("{label}: {e}"))),
            },
            FieldType::LevelRoleMap => match parse_level_role_map(raw) {
                Ok(value) => {
                    values.insert(field.name.clone(), value.unwrap_or(Value::Null));
                }
                Err(errs) => errors.extend(errs.iter().map(|e| format!("{label}: {e}"))),
            },
            FieldType::ScheduleList => match parse_schedule_list(raw) {
                Ok(Some(entries)) => {
                    values.insert(
                        field.name.clone(),
                        Value::Array(
                            entries
                                .iter()
                                .map(|e| {
                                    serde_json::json!({
                                        "time": e.time,
                                        "message": e.message,
                                    })
                                })
                                .collect(),
                        ),
                    );
                }
                Ok(None) => {
                    values.insert(field.name.clone(), Value::Null);
                }
                Err(errs) => errors.extend(errs.iter().map(|e| format!("{label}: {e}"))),
            },
            FieldType::Preset => {
                let ok = raw
                    .as_str()
                    .is_some_and(|s| field.preset_values.contains_key(s));
                if let Some(s) = raw.as_str().filter(|_| ok) {
                    if let Some(preset) = field.preset_values.get(s).and_then(|v| v.as_object()) {
                        for (k, v) in preset {
                            values.insert(k.clone(), v.clone());
                        }
                    }
                } else {
                    errors.push(format!("{label}: 選択肢から選んでください"));
                }
            }
        }
    }

    if !errors.is_empty() {
        return SanitizeResult::Err(errors);
    }
    SanitizeResult::Ok(values)
}

/// itemPattern の照合。仕様表にある正規表現は ACTION_ID_PATTERN のみで、
/// それ以外のパターン文字列は照合対象が無いため一致扱いにする。
fn matches_item_pattern(pattern: &str, value: &str) -> bool {
    if pattern == "^[a-z0-9_]+:[a-z0-9_]+(:[a-z0-9_]+)?$" {
        return is_action_id(value);
    }
    true
}

/// マージ後のセクションに対して、有効化の前提条件を確かめる。
/// 原本: validateSectionGuards。
pub fn validate_section_guards(spec: &SectionSpec, merged_section: Option<&Value>) -> Vec<String> {
    let empty = Map::new();
    let section = match merged_section {
        Some(v) if v.is_object() => v.as_object().unwrap(),
        _ => &empty,
    };
    let mut errors = Vec::new();
    for guard in &spec.guards {
        if section.get(&guard.flag) != Some(&Value::Bool(true)) {
            continue;
        }
        let missing_needs = guard
            .needs
            .iter()
            .any(|name| is_empty_setting_value(section.get(name)));
        let missing_any = !guard.needs_any.is_empty()
            && guard
                .needs_any
                .iter()
                .all(|name| is_empty_setting_value(section.get(name)));
        if missing_needs || missing_any {
            errors.push(guard.message.clone());
        }
    }
    errors
}

/// Bot の GuildSettings.update と同じ意味でセクションをマージする。
/// 戻り値が None のときはギルド行そのものを削除する。原本: mergeGuildSettings。
pub fn merge_guild_settings(
    current: Option<&Value>,
    section: &str,
    values: &Map<String, Value>,
) -> Option<Value> {
    let mut guild: Map<String, Value> = match current {
        Some(v) if v.is_object() => v.as_object().unwrap().clone(),
        _ => Map::new(),
    };
    let mut merged: Map<String, Value> = match guild.get(section) {
        Some(v) if v.is_object() => v.as_object().unwrap().clone(),
        _ => Map::new(),
    };
    for (name, value) in values {
        if value.is_null() {
            merged.remove(name);
        } else {
            merged.insert(name.clone(), value.clone());
        }
    }
    if !merged.is_empty() {
        guild.insert(section.to_string(), Value::Object(merged));
    } else {
        guild.remove(section);
    }
    if guild.is_empty() {
        None
    } else {
        Some(Value::Object(guild))
    }
}

/// 検証済みの入力をギルド設定全体へ反映する。原本: applySectionValues。
pub fn apply_section_values(
    current: Option<&Value>,
    spec: &SectionSpec,
    values: &Map<String, Value>,
) -> Option<Value> {
    if !spec.map_section {
        return merge_guild_settings(current, &spec.section, values);
    }
    let mut guild: Map<String, Value> = match current {
        Some(v) if v.is_object() => v.as_object().unwrap().clone(),
        _ => Map::new(),
    };
    let field_name = spec.fields.first().map(|f| f.name.clone());
    let parsed = field_name.as_ref().and_then(|name| values.get(name));
    let is_empty = match parsed {
        None | Some(Value::Null) => true,
        Some(Value::Object(map)) => map.is_empty(),
        _ => false,
    };
    if is_empty {
        guild.remove(&spec.section);
    } else if let Some(parsed) = parsed {
        guild.insert(spec.section.clone(), parsed.clone());
    }
    if guild.is_empty() {
        None
    } else {
        Some(Value::Object(guild))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_preserves_big_ints_as_tokens() {
        let value = parse_json_preserving_ints(
            r#"{"id":123456789012345678,"small":42,"neg":-123456789012345678,"f":1.5,"s":"x","arr":[9007199254740991,9007199254740993]}"#,
        )
        .unwrap();
        assert_eq!(value["id"], json!("#int:123456789012345678"));
        assert_eq!(value["small"], json!(42));
        // 符号付きは原本でも番兵化されない（/^\d+$/ に一致しない）。
        assert!(value["neg"].is_number(), "{}", value["neg"]);
        assert_eq!(value["f"], json!(1.5));
        assert_eq!(value["arr"][0], json!(9007199254740991u64));
        assert_eq!(value["arr"][1], json!("#int:9007199254740993"));
    }

    #[test]
    fn parse_rejects_trailing_and_broken() {
        assert!(parse_json_preserving_ints("{} garbage").is_err());
        assert!(parse_json_preserving_ints("{").is_err());
        assert!(parse_json_preserving_ints("").is_err());
    }

    #[test]
    fn stringify_restores_tokens_to_raw_numbers() {
        let value = json!({
            "id": "#int:123456789012345678",
            "name": "ago",
            "n": 7,
            "nested": {"ids": ["#int:42", "plain"]},
            "nothing": null,
            "flag": true,
        });
        let text = stringify_with_ints(&value);
        // キー順は serde_json の BTreeMap 順（原本は挿入順）だが、値の変換は一致。
        assert!(text.contains("\"id\":123456789012345678"), "{text}");
        assert!(text.contains("\"ids\":[42,\"plain\"]"), "{text}");
        assert!(text.contains("\"n\":7"), "{text}");
        // 往復で元に戻る。
        let back = parse_json_preserving_ints(&text).unwrap();
        assert_eq!(back["id"], json!("#int:123456789012345678"));
        assert_eq!(back["nested"]["ids"][0], json!(42));
    }

    #[test]
    fn unwrap_id_variants() {
        assert_eq!(unwrap_id(&json!("#int:123")), "123");
        assert_eq!(unwrap_id(&json!(456)), "456");
        assert_eq!(unwrap_id(&json!(7.9)), "7");
        assert_eq!(unwrap_id(&json!("789")), "789");
        assert_eq!(unwrap_id(&json!(null)), "");
        assert_eq!(unwrap_id(&json!(true)), "");
    }

    #[test]
    fn avatar_urls() {
        assert_eq!(
            user_avatar_url("123", Some("abc")),
            "https://cdn.discordapp.com/avatars/123/abc.png?size=64"
        );
        assert_eq!(
            user_avatar_url("123", Some("a_xyz")),
            "https://cdn.discordapp.com/avatars/123/a_xyz.gif?size=64"
        );
        // (123456789012345678 >> 22) % 6 = 0（原本の BigInt 計算と一致）。
        assert_eq!(
            user_avatar_url("123456789012345678", None),
            "https://cdn.discordapp.com/embed/avatars/0.png"
        );
        assert_eq!(
            user_avatar_url("not-a-number", None),
            "https://cdn.discordapp.com/embed/avatars/0.png"
        );
    }
}

#[cfg(test)]
mod dashboard_tests {
    use super::*;
    use serde_json::json;

    fn sanitize(section: &str, input: Value) -> SanitizeResult {
        let spec = section_spec(section).unwrap();
        sanitize_section_input(&spec, &input)
    }

    fn ok_values(result: SanitizeResult) -> Map<String, Value> {
        match result {
            SanitizeResult::Ok(values) => values,
            SanitizeResult::Err(errors) => panic!("expected ok, got {errors:?}"),
        }
    }

    fn err_values(result: SanitizeResult) -> Vec<String> {
        match result {
            SanitizeResult::Ok(values) => panic!("expected err, got {values:?}"),
            SanitizeResult::Err(errors) => errors,
        }
    }

    #[test]
    fn sections_table_shape() {
        let sections = setting_sections();
        assert_eq!(sections.len(), 28);
        assert!(section_spec("assist_welcome").is_some());
        assert!(section_spec("bump_rta").is_some());
        assert_eq!(
            section_spec("bump_rta").unwrap().external.as_deref(),
            Some("bump_rta")
        );
        assert!(section_spec("bot_control").unwrap().map_section);
        assert!(section_spec("no_such").is_none());
        let categories = section_categories();
        assert_eq!(categories.len(), 4);
        assert_eq!(category_of("assist_welcome").unwrap().id, "assist");
        assert_eq!(category_of("ticket").unwrap().id, "tools");
    }

    #[test]
    fn permissions_and_guild_normalization() {
        assert!(has_manage_guild("8"));
        assert!(has_manage_guild("32"));
        assert!(has_manage_guild("40"));
        assert!(!has_manage_guild("16"));
        assert!(!has_manage_guild("0"));
        assert!(!has_manage_guild("abc"));
        // 巨大な権限文字列でも下位ビットで判定できる。
        assert!(has_manage_guild("10995116277768")); // 2^43 + 8

        let guild = normalize_oauth_guild(&json!({
            "id": "123456789012345678", "name": "鯖", "icon": null,
            "owner": false, "permissions": "32",
        }))
        .unwrap();
        assert_eq!(guild.id, "123456789012345678");
        // permissions_new が優先される。
        let guild2 = normalize_oauth_guild(&json!({
            "id": 42, "name": "x", "permissions": 0, "permissions_new": "8",
        }))
        .unwrap();
        assert_eq!(guild2.id, "42");
        assert_eq!(guild2.permissions, "8");
        // name が無い・permissions が無いものは落ちる。
        assert!(normalize_oauth_guild(&json!({"id": "1", "permissions": "0"})).is_none());
        assert!(normalize_oauth_guild(&json!({"id": "1", "name": "x"})).is_none());

        let manageable = manageable_guilds(vec![guild.clone(), guild2]);
        assert_eq!(manageable.len(), 2);
    }

    #[test]
    fn snowflake_and_icon() {
        assert!(is_snowflake("12345678901234567"));
        assert!(is_snowflake("12345678901234567890"));
        assert!(!is_snowflake("1234567890123456"));
        assert!(!is_snowflake("12345678901234567a"));
        assert_eq!(
            guild_icon_url("111", Some("a_hash")),
            Some("https://cdn.discordapp.com/icons/111/a_hash.gif?size=64".to_string())
        );
        assert_eq!(guild_icon_url("111", None), None);
    }

    #[test]
    fn sanitize_channel_and_bool() {
        let values = ok_values(sanitize(
            "assist_starboard",
            json!({"enabled": true, "channel_id": "123456789012345678", "threshold": 3}),
        ));
        assert_eq!(values["channel_id"], json!("#int:123456789012345678"));
        assert_eq!(values["threshold"], json!(3));
        // 空文字列は null（項目を消す）。
        let values = ok_values(sanitize("assist_starboard", json!({"channel_id": "  "})));
        assert_eq!(values["channel_id"], Value::Null);
        // 数値 ID は文字列でないためエラー。
        let errors = err_values(sanitize("assist_starboard", json!({"channel_id": 123})));
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("IDは文字列で入力してください"));
        // 未知の項目は即エラー。
        let errors = err_values(sanitize("assist_starboard", json!({"bogus": 1})));
        assert_eq!(errors, vec!["扱えない項目です: bogus".to_string()]);
        // bool でない enabled。
        let errors = err_values(sanitize("assist_starboard", json!({"enabled": "yes"})));
        assert!(errors[0].contains("オン/オフの値が必要です"));
        // enum_number の選択肢外。
        let errors = err_values(sanitize("assist_starboard", json!({"threshold": 42})));
        assert!(errors[0].contains("選択肢から選んでください"));
    }

    #[test]
    fn sanitize_maps_and_lists() {
        // emoji_role_map（文字列形式）。
        let values = ok_values(sanitize(
            "assist_reactionroles",
            json!({"mappings": "⭐=123456789012345678\n👍:234567890123456789"}),
        ));
        assert_eq!(values["mappings"]["⭐"], json!("#int:123456789012345678"));
        // level_role_map（キー順は serde_json の Map 順になるため順不同で見る。
        // 原本は JS の整数キー順で 2, 10 の順になる）。
        let values = ok_values(sanitize(
            "assist_leveling",
            json!({"role_rewards": "10=123456789012345678\n2=234567890123456789"}),
        ));
        assert_eq!(
            values["role_rewards"],
            json!({"2": "#int:234567890123456789", "10": "#int:123456789012345678"})
        );
        // schedule_list はゼロ埋めされる。
        let values = ok_values(sanitize(
            "assist_timed",
            json!({"schedules": "9:05 おはよう\n21:00 定例会"}),
        ));
        assert_eq!(values["schedules"][0]["time"], json!("09:05"));
        // rate_map: BOT fixer 自身は黙って除かれる。
        let values = ok_values(sanitize(
            "command_control",
            json!({"rates": "general:money_panel 10 3600\nsupport:bot_fixer 5 60"}),
        ));
        assert_eq!(
            values["rates"],
            json!({"general:money_panel": {"count": 10, "window_seconds": 3600}})
        );
        // text_list の excludeValues（support:bot_fixer）も除かれる。
        let values = ok_values(sanitize(
            "command_control",
            json!({"actions": "general:money_panel\nsupport:bot_fixer"}),
        ));
        assert_eq!(values["actions"], json!(["general:money_panel"]));
        // bot_rule_map（mapSection）。
        let values = ok_values(sanitize(
            "bot_control",
            json!({"rules": "123456789012345678 234567890123456789,345678901234567890 20 3600"}),
        ));
        assert_eq!(
            values["rules"]["123456789012345678"]["allowed_channel_ids"],
            json!(["#int:234567890123456789", "#int:345678901234567890"])
        );
        assert_eq!(
            values["rules"]["123456789012345678"]["rate"],
            json!({"count": 20, "window_seconds": 3600})
        );
        // 自分自身は対象にできない。
        let errors = err_values(sanitize(
            "bot_control",
            json!({"rules": "1476636487784337428 234567890123456789"}),
        ));
        assert!(errors
            .iter()
            .any(|e| e.contains("AGO BOT 自身は対象にできません")));
    }

    #[test]
    fn guards_and_merge() {
        let spec = section_spec("assist_starboard").unwrap();
        // enabled だが channel_id が無いとガードに引っかかる。
        let merged = merge_guild_settings(None, "assist_starboard", &{
            let mut m = Map::new();
            m.insert("enabled".to_string(), json!(true));
            m
        });
        let errors = validate_section_guards(
            &spec,
            merged.as_ref().and_then(|v| v.get("assist_starboard")),
        );
        assert_eq!(errors.len(), 1);
        // needsAny（assist_stats）。
        let spec = section_spec("assist_stats").unwrap();
        let mut m = Map::new();
        m.insert("enabled".to_string(), json!(true));
        let merged = merge_guild_settings(None, "assist_stats", &m);
        let errors =
            validate_section_guards(&spec, merged.as_ref().and_then(|v| v.get("assist_stats")));
        assert_eq!(errors.len(), 1);
        // null を入れると項目が消え、セクションが空なら行自体が消える。
        let mut m = Map::new();
        m.insert("enabled".to_string(), Value::Null);
        let merged = merge_guild_settings(merged.as_ref(), "assist_stats", &m);
        assert!(merged.is_none());
    }

    #[test]
    fn apply_section_values_map_section() {
        let spec = section_spec("bot_control").unwrap();
        let values = ok_values(sanitize(
            "bot_control",
            json!({"rules": "123456789012345678 234567890123456789"}),
        ));
        let merged = apply_section_values(None, &spec, &values).unwrap();
        assert!(merged["bot_control"]["123456789012345678"].is_object());
        // 空の対応表はセクション削除になる。
        let values = ok_values(sanitize("bot_control", json!({"rules": ""})));
        let merged = apply_section_values(Some(&merged), &spec, &values);
        assert!(merged.is_none());
    }

    #[test]
    fn reaction_roles_coupling() {
        let existing = json!({
            "channel_id": "#int:111111111111111111",
            "message_id": "#int:222222222222222222",
            "mappings": {"⭐": "#int:333333333333333333"},
        });
        // チャンネル変更＋メッセージ据え置き → メッセージと対応表が消える。
        let mut values = Map::new();
        values.insert("channel_id".to_string(), json!("#int:444444444444444444"));
        values.insert("message_id".to_string(), json!("#int:222222222222222222"));
        values.insert(
            "mappings".to_string(),
            json!({"⭐": "#int:333333333333333333"}),
        );
        let coupled = apply_reaction_roles_coupling(&values, Some(&existing));
        assert_eq!(coupled["message_id"], Value::Null);
        assert_eq!(coupled["mappings"], Value::Null);
        // メッセージ変更＋対応表据え置き → 対応表だけ消える。
        let mut values = Map::new();
        values.insert("channel_id".to_string(), json!("#int:111111111111111111"));
        values.insert("message_id".to_string(), json!("#int:555555555555555555"));
        values.insert(
            "mappings".to_string(),
            json!({"⭐": "#int:333333333333333333"}),
        );
        let coupled = apply_reaction_roles_coupling(&values, Some(&existing));
        assert_eq!(coupled["message_id"], json!("#int:555555555555555555"));
        assert_eq!(coupled["mappings"], Value::Null);
    }

    #[test]
    fn reconcile_schedules_keeps_ids() {
        let entries = vec![
            ScheduleEntry {
                time: "21:00".to_string(),
                message: "定例".to_string(),
            },
            ScheduleEntry {
                time: "09:00".to_string(),
                message: "新規".to_string(),
            },
        ];
        let existing = json!([
            {"id": "aaaa", "time": "21:00", "message": "定例", "last_sent": "2026-12-01"},
            {"id": "bbbb", "time": "08:00", "message": "消える"},
        ]);
        let mut n = 0;
        let out = reconcile_schedules(&entries, Some(&existing), || {
            n += 1;
            format!("new{n}")
        });
        assert_eq!(out[0]["id"], json!("aaaa"));
        assert_eq!(out[0]["last_sent"], json!("2026-12-01"));
        assert_eq!(out[1]["id"], json!("new1"));
    }

    #[test]
    fn rate_map_object_form_and_errors() {
        let parsed =
            parse_rate_map(&json!({"general:x": {"count": 3, "window_seconds": 120}})).unwrap();
        assert_eq!(
            parsed,
            Some(json!({"general:x": {"count": 3, "window_seconds": 120}}))
        );
        assert_eq!(parse_rate_map(&json!("")).unwrap(), None);
        let errors = parse_rate_map(&json!("bad line")).unwrap_err();
        assert_eq!(errors.len(), 1);
        let errors = parse_rate_map(&json!("general:x 0 3600")).unwrap_err();
        assert!(errors[0].contains("回数は1〜1000"));
    }

    #[test]
    fn module_enabled_cases() {
        let welcome = section_spec("assist_welcome").unwrap();
        assert!(module_enabled(
            &welcome,
            Some(&json!({"goodbye_enabled": true}))
        ));
        assert!(!module_enabled(
            &welcome,
            Some(&json!({"welcome_enabled": false}))
        ));
        let bump = section_spec("bump_rta").unwrap();
        assert!(module_enabled(&bump, None));
        assert!(!module_enabled(
            &bump,
            Some(&json!({"notifications_enabled": false}))
        ));
        let control = section_spec("command_control").unwrap();
        assert!(!module_enabled(&control, Some(&json!({"mode": "off"}))));
        assert!(module_enabled(&control, Some(&json!({"mode": "deny"}))));
    }
}
