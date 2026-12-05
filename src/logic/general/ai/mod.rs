//! general/ai: `!ai` チャット系の純粋ロジック。
//!
//! 元: core/general/ai/ 配下の各モジュール（HTTP 呼び出し・Discord 配線・
//! ファイル保存は対象外で、各サブモジュールが「取得済みデータを受け取って
//! 判定・整形する」部分だけを移植している）。
//!
//! - provider_router: ai_provider_router.py（経路解決・free 判定・モデル目録の絞り込み）
//! - deepai_code: ai_deepai_code.py（目録パース・free ガード・エラー変換）
//! - omnirush: ai_omnirush.py（許可モデル・CLI 引数の組み立て）
//! - sarashina: sarashina.py（API キーの解決順・クールダウン計算）
//! - coder_service: coder_service.py（CLI 出力の結果抽出）
//! - preferences: ai_preferences.py（保存値の読み出し条件）
//! - cog: cog.py（保存モデルの解決・履歴判定のパース）
//! - context: ai_context.py（オプション解析・URL 抽出/検査・整形）
//! - input: ai_input.py（添付ファイルの検査と本文組み立て）
//! - latex: ai_latex.py（数式の検出・Unicode 変換・描画前処理）
//! - web_search_tool: ai_web_search.py（ツール定義・応答本文の取り出し）

pub mod coder_service;
pub mod cog;
pub mod context;
pub mod deepai_code;
pub mod input;
pub mod latex;
pub mod omnirush;
pub mod preferences;
pub mod provider_router;
pub mod sarashina;
pub mod web_search_tool;

/// 環境変数の読み取り口。Python の `os.getenv` 相当を、配線側が実環境で、
/// テストが表で差し替えられるよう関数として受ける。
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// `os.getenv(key, "")` 相当（未設定は空文字）。
pub fn env_or(env: Env<'_>, key: &str) -> String {
    env(key).unwrap_or_default()
}

// ---------------------------------------------------------------------
// 最小 JSON 型（依存追加を避けるための同梱実装。trpg / circulation と同じ流儀）
// ---------------------------------------------------------------------

/// JSON 値。オブジェクトは挿入順を保つ。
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

    pub fn as_obj(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Obj(pairs) => Some(pairs),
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

/// オブジェクトを組み立てる。
pub fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// オブジェクトへの代入（Python の dict 代入と同じく既存キーは位置を保って置換）。
pub fn obj_set(pairs: &mut Vec<(String, Json)>, key: &str, value: Json) {
    if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        pairs.push((key.to_string(), value));
    }
}

/// Python の真偽判定（truthiness）。
pub fn py_truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Int(n)) => *n != 0,
        Some(Json::Num(n)) => *n != 0.0,
        Some(Json::Str(s)) => !s.is_empty(),
        Some(Json::Arr(items)) => !items.is_empty(),
        Some(Json::Obj(pairs)) => !pairs.is_empty(),
    }
}

/// Python の `str(v)` 相当。コンテナは JSON 形式で出す（原本がコンテナを
/// 文字列化する通常経路は無い）。
pub fn py_str(value: &Json) -> String {
    match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e16 {
                format!("{n:.1}")
            } else {
                format!("{n}")
            }
        }
        Json::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Json::Null => "None".to_string(),
        Json::Arr(_) | Json::Obj(_) => dump_json(value),
    }
}

/// `value or ""` を文字列化したもの（falsy は空文字）。
pub fn py_str_or_empty(value: Option<&Json>) -> String {
    if py_truthy(value) {
        py_str(value.unwrap())
    } else {
        String::new()
    }
}

/// Python の `int(v)` 相当の変換。変換できなければ None。
/// 文字列のアンダースコア区切り（"1_0"）は受理しない。
pub fn py_int(value: &Json) -> Option<i64> {
    match value {
        Json::Bool(b) => Some(if *b { 1 } else { 0 }),
        Json::Int(n) => Some(*n),
        Json::Num(n) => {
            if n.is_finite() && n.abs() < 9.3e18 {
                Some(*n as i64)
            } else {
                None
            }
        }
        Json::Str(s) => parse_py_int(s),
        _ => None,
    }
}

/// Python の `int(str)` 相当（前後空白・符号を許す）。
pub fn parse_py_int(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let (sign, digits) = match t.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i64>().ok().map(|v| v * sign)
}

/// Python の `float(str)` 相当の変換（前後空白を許す）。
pub fn parse_py_float(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    match t {
        "inf" | "Infinity" | "infinity" | "+inf" | "+Infinity" => return Some(f64::INFINITY),
        "-inf" | "-Infinity" => return Some(f64::NEG_INFINITY),
        "nan" | "NaN" => return Some(f64::NAN),
        _ => {}
    }
    t.parse::<f64>().ok()
}

/// Python の `s[:n]`（文字数での切り捨て）。
pub fn trunc_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// 文字数（Python の `len(str)` = コードポイント数）。
pub fn char_len(s: &str) -> usize {
    s.chars().count()
}

// ---------------------------------------------------------------------
// JSON パーサ / シリアライザ（json.loads / json.dumps の再現に必要な範囲）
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
    parser.skip_ws();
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
        match self.peek()? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' => self.parse_literal("true", Json::Bool(true)),
            b'f' => self.parse_literal("false", Json::Bool(false)),
            b'n' => self.parse_literal("null", Json::Null),
            _ => self.parse_number(),
        }
    }

    fn parse_literal(&mut self, literal: &str, value: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Some(value)
        } else {
            None
        }
    }

    fn parse_object(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Json::Obj(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            self.skip_ws();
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
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Json::Arr(items));
        }
        loop {
            self.skip_ws();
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
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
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
                            let cp = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // サロゲートペア
                                if self.peek() == Some(b'\\') {
                                    self.pos += 1;
                                    if self.peek() == Some(b'u') {
                                        self.pos += 1;
                                        let low = self.parse_hex4()?;
                                        let c = 0x10000
                                            + ((cp - 0xD800) << 10)
                                            + (low.wrapping_sub(0xDC00));
                                        out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                    } else {
                                        return None;
                                    }
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // UTF-8 の継続バイトはそのまま通す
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

    fn parse_hex4(&mut self) -> Option<u32> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let value = u32::from_str_radix(text, 16).ok()?;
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
        if self.pos == start {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if !is_float {
            if let Ok(value) = text.parse::<i64>() {
                return Some(Json::Int(value));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

/// `json.dumps(..., ensure_ascii=False)` の既定形式（区切りは `, ` と `: `）。
pub fn dump_json(value: &Json) -> String {
    let mut out = String::new();
    dump_into(value, &mut out);
    out
}

fn dump_into(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(n) => out.push_str(&n.to_string()),
        Json::Num(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e16 {
                out.push_str(&format!("{n:.1}"));
            } else {
                out.push_str(&format!("{n}"));
            }
        }
        Json::Str(s) => dump_str(s, out),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_into(item, out);
            }
            out.push(']');
        }
        Json::Obj(pairs) => {
            out.push('{');
            for (i, (key, item)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_str(key, out);
                out.push_str(": ");
                dump_into(item, out);
            }
            out.push('}');
        }
    }
}

fn dump_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------
// base64（標準 / URL セーフ）
// ---------------------------------------------------------------------

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64_URLSAFE_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// 標準 base64 エンコード（`base64.b64encode`）。
pub fn b64_encode(data: &[u8]) -> String {
    encode_with(data, B64_ALPHABET)
}

/// URL セーフ base64 デコード（`base64.urlsafe_b64decode`。失敗は None）。
pub fn b64_urlsafe_decode(text: &str) -> Option<Vec<u8>> {
    decode_with(text, B64_URLSAFE_ALPHABET)
}

/// 標準 base64 デコード（`base64.b64decode`。validate=False 相当で
/// アルファベット外の文字（改行など）は読み飛ばす。失敗は None）。
pub fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let filtered: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '/' || *c == '=')
        .collect();
    decode_with(&filtered, B64_ALPHABET)
}

fn encode_with(data: &[u8], alphabet: &[u8; 64]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(alphabet[(n >> 18) as usize & 63] as char);
        out.push(alphabet[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            alphabet[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            alphabet[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn decode_with(text: &str, alphabet: &[u8; 64]) -> Option<Vec<u8>> {
    let mut values = Vec::new();
    for c in text.chars() {
        if c == '=' {
            break;
        }
        let value = alphabet.iter().position(|&a| a as char == c)?;
        values.push(value as u32);
    }
    let mut out = Vec::new();
    for chunk in values.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, v) in chunk.iter().enumerate() {
            n |= v << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// パーセントデコード（`urllib.parse.unquote`。`plus_as_space` は unquote_plus 相当）。
pub fn percent_decode(text: &str, plus_as_space: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `urllib.parse.quote_plus`（安全文字は英数字と `_.-~`、空白は `+`）。
pub fn quote_plus(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let value =
            parse_json_str(r#"{"a": [1, 2.5, "x", true, null], "b": {"c": "日本"}}"#).unwrap();
        assert_eq!(value.get("a").unwrap().as_arr().unwrap().len(), 5);
        assert_eq!(
            dump_json(&value),
            r#"{"a": [1, 2.5, "x", true, null], "b": {"c": "日本"}}"#
        );
        assert_eq!(parse_json_str("{"), None);
        assert_eq!(parse_json_str("[1,]"), None);
    }

    #[test]
    fn py_conversions() {
        assert_eq!(py_int(&Json::Num(5.9)), Some(5));
        assert_eq!(py_int(&Json::Str(" 15 ".into())), Some(15));
        assert_eq!(py_int(&Json::Bool(true)), Some(1));
        assert_eq!(py_int(&Json::Str("abc".into())), None);
        assert_eq!(py_str(&Json::Num(3.0)), "3.0");
        assert_eq!(py_str(&Json::Bool(false)), "False");
        assert!(py_truthy(Some(&Json::Str("x".into()))));
        assert!(!py_truthy(Some(&Json::Int(0))));
    }

    #[test]
    fn base64_and_quote() {
        assert_eq!(b64_encode(b"\x89PNG"), "iVBORw==");
        assert_eq!(b64_encode(b""), "");
        let encoded = "aHR0cHM6Ly9leGFtcGxlLm5ldC9wYWdl";
        assert_eq!(
            String::from_utf8(b64_urlsafe_decode(encoded).unwrap()).unwrap(),
            "https://example.net/page"
        );
        assert_eq!(quote_plus("a b&c"), "a+b%26c");
        assert_eq!(percent_decode("a%20b+c", true), "a b c");
        assert_eq!(percent_decode("a%20b+c", false), "a b+c");
        // 標準デコードは改行を読み飛ばす（b64decode の validate=False）。
        assert_eq!(
            b64_decode("aHR0\ncHM6 Ly9leGFtcGxl").as_deref(),
            Some(b"https://example".as_slice())
        );
        assert_eq!(b64_decode("a"), None);
    }
}
