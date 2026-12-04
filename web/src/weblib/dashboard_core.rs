//! ダッシュボードの純粋ロジックのうち、JSON 境界と CDN URL の部分。
//!
//! 原本: deshihito/BOT web/lib/dashboard-core.ts（全体は設定スキーマ等を含む
//! 大物で、本バッチでは bot-api 境界に必要な部分だけを移植する）。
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
