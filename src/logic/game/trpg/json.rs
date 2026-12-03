//! 最小限の JSON 値とパーサ/シリアライザ（依存追加を避けるための同梱実装）。
//!
//! 元: Python の dict / list / int / float / str / bool / None と
//!     json.loads / json.dumps の再現に必要な範囲。
//! circulation / gambling と同じ流儀で、モジュール内に閉じて持つ。
//!
//! - オブジェクトは挿入順を保つ `Vec<(String, Json)>` で表す
//!   （Python の dict の挿入順・json.dumps の出力順を再現するため）。
//! - 整数リテラルは `Json::Int`、小数・指数表記は `Json::Num` になり、
//!   Python の int / float の区別（isinstance 判定）を再現できる。
//! - `dump_json` は `json.dumps(..., ensure_ascii=False)` の既定形式
//!   （区切りは `, ` と `: `、非 ASCII はそのまま）を再現する。

/// JSON 値。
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
}

/// オブジェクトへの挿入（Python の dict 代入と同じく既存キーは置き換え、
/// 位置は元のまま）。
pub fn obj_set(pairs: &mut Vec<(String, Json)>, key: &str, value: Json) {
    if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        pairs.push((key.to_string(), value));
    }
}

/// オブジェクトを組み立てる。
pub fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// 順序付き文字列→整数マップを Json オブジェクトにする。
pub fn int_map_to_json(map: &[(String, i64)]) -> Json {
    Json::Obj(
        map.iter()
            .map(|(k, v)| (k.clone(), Json::Int(*v)))
            .collect(),
    )
}

/// Python の `int(v)` 相当の変換。変換できなければ None
/// （Python では例外になる箇所。呼び出し側が握りつぶすか伝播させる）。
/// bool は int として 1 / 0、float は 0 方向切り捨て、文字列は前後の
/// 空白を除いて整数として読む（`int("3.5")` は Python でも例外なので None）。
pub fn py_int(value: &Json) -> Option<i64> {
    match value {
        Json::Int(n) => Some(*n),
        Json::Num(n) => Some(*n as i64),
        Json::Bool(b) => Some(if *b { 1 } else { 0 }),
        Json::Str(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Python の真理値判定（`bool(v)` / `v or default` の条件部）。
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

/// Python の `str(v)` 相当の文字列化。
/// 配列・オブジェクトは Python では repr（単一引用符）になるが、ここでは
/// JSON 形式で出す（GM 応答の narration 等がコンテナになる通常経路は無い）。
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

/// Python の `s[:n]`（文字数での切り捨て）。
pub fn trunc_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// ---------------------------------------------------------------------
// パーサ（json.loads の再現に必要な範囲）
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
                                        if !(0xDC00..0xE000).contains(&lo) {
                                            return None;
                                        }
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
// シリアライザ（json.dumps(..., ensure_ascii=False) の既定形式）
// ---------------------------------------------------------------------

/// `json.dumps(value, ensure_ascii=False)` 相当の文字列化。
/// 区切りは `, ` / `: `、非 ASCII はそのまま出す。
/// float の表記は Python の repr と細部が異なり得る（通常経路の値は整数）。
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
            for (i, (k, v)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_str(k, out);
                out.push_str(": ");
                dump_into(v, out);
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
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_dump_roundtrip() {
        let text = r#"{"a": 1, "b": [true, null, "x漢字"], "c": 2.5}"#;
        let value = parse_json_str(text).unwrap();
        assert_eq!(value.get("a"), Some(&Json::Int(1)));
        assert_eq!(dump_json(&value), text);
    }

    #[test]
    fn parse_rejects_garbage() {
        assert_eq!(parse_json_str(""), None);
        assert_eq!(parse_json_str("{"), None);
        assert_eq!(parse_json_str("[1,"), None);
        assert_eq!(parse_json_str("1 2"), None);
    }

    #[test]
    fn py_int_conversions() {
        assert_eq!(py_int(&Json::Int(-3)), Some(-3));
        assert_eq!(py_int(&Json::Num(3.9)), Some(3));
        assert_eq!(py_int(&Json::Num(-3.9)), Some(-3));
        assert_eq!(py_int(&Json::Bool(true)), Some(1));
        assert_eq!(py_int(&Json::Str(" 42 ".into())), Some(42));
        assert_eq!(py_int(&Json::Str("3.5".into())), None);
        assert_eq!(py_int(&Json::Null), None);
    }

    #[test]
    fn py_truthy_rules() {
        assert!(!py_truthy(None));
        assert!(!py_truthy(Some(&Json::Int(0))));
        assert!(py_truthy(Some(&Json::Int(-1))));
        assert!(!py_truthy(Some(&Json::Str(String::new()))));
        assert!(py_truthy(Some(&Json::Str("0".into()))));
        assert!(!py_truthy(Some(&Json::Arr(vec![]))));
    }

    #[test]
    fn duplicate_keys_replace_in_place() {
        let value = parse_json_str(r#"{"a": 1, "b": 2, "a": 3}"#).unwrap();
        assert_eq!(dump_json(&value), r#"{"a": 3, "b": 2}"#);
    }
}
