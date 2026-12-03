//! 最小限の JSON 値（依存追加を避けるための同梱実装）。
//!
//! 元: Python の dict / list / int / float / str / bool / None。
//!     MIQ の設定 (miq.py の MIQ_DEFAULT_PREFS まわり) は dict のキー順と
//!     isinstance 判定が意味を持つため、オブジェクトは挿入順を保つ
//!     `Vec<(String, Json)>` で表し、整数と小数を区別する。
//!     circulation / gambling / trpg と同じ流儀でモジュール内に閉じて持つ。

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

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の真値判定 (bool(value))。
    pub fn py_truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(i) => *i != 0,
            Json::Num(f) => *f != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(a) => !a.is_empty(),
            Json::Obj(o) => !o.is_empty(),
        }
    }
}

/// Python の空白判定 (str.isspace 相当)。Rust の White_Space に
/// Python が空白扱いする \x1c-\x1f を加えたもの。
pub fn py_is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python の str.strip() (両端の空白除去)。
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(py_is_space)
}

/// Python の str.rstrip() (末尾の空白除去)。
pub fn py_rstrip(s: &str) -> &str {
    s.trim_end_matches(py_is_space)
}

/// Python の round() (銀行丸め: 0.5 は偶数側へ)。
pub fn py_round(x: f64) -> i64 {
    let f = x.floor();
    let diff = x - f;
    let r = if diff < 0.5 {
        f
    } else if diff > 0.5 {
        f + 1.0
    } else if (f as i64) % 2 == 0 {
        f
    } else {
        f + 1.0
    };
    r as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truthy_and_round() {
        assert!(!Json::Null.py_truthy());
        assert!(Json::Int(2).py_truthy());
        assert!(!Json::Str(String::new()).py_truthy());
        assert_eq!(py_round(0.5), 0);
        assert_eq!(py_round(1.5), 2);
        assert_eq!(py_round(2.5), 2);
        assert_eq!(py_round(73.6), 74);
        assert_eq!(py_round(147.2), 147);
    }
}
