//! ダイス表記パーサとロール。元: core/game/dice/cog.py
//!
//! 対応形式: `1d100`, `3d8`, `4id7`, `1dany`。`id` は `d` の互換表記。
//! 面数は最大1000桁（Python版の任意精度に合わせ、10進文字列ベースで処理する）。
//! 末尾の ` int8` は合計を8進数で出す互換仕様（Python版は `oct()`）。

use rand::Rng;

pub const MAX_SIDES_DIGITS: usize = 1000;
pub const MAX_DICE_COUNT: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sides {
    /// 1..=sides（10進文字列、最大1000桁）
    Value(String),
    /// `any`: 1..=10^1000 から決める
    Any,
    /// 範囲外（Python版の -1 センチネル）
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDice {
    pub count: u32,
    pub operator: String,
    pub sides: Sides,
    pub int8: bool,
}

/// Python版 `parse_dice_message` の移植。形式が合わなければ None。
pub fn parse_dice_message(content: &str) -> Option<ParsedDice> {
    let s = content.trim();
    // ^([0-9]+)(id|d)(any|[0-9]+)(?:\s+(int8))?$
    let (count_text, rest) = split_leading_digits(s)?;
    let (operator, rest) = if let Some(r) = rest.strip_prefix("id") {
        ("id", r)
    } else {
        let r = rest.strip_prefix('d')?;
        ("d", r)
    };
    let (sides_text, rest) = if let Some(r) = rest.strip_prefix("any") {
        ("any", r)
    } else {
        split_leading_digits(rest)?
    };
    let int8 = match rest {
        "" => false,
        r => {
            let t = r.trim_start();
            if t == "int8" && r.len() > t.len() {
                true
            } else {
                return None;
            }
        }
    };
    let count: u32 = count_text.parse().ok()?;
    if !(1..=MAX_DICE_COUNT).contains(&count) {
        return Some(ParsedDice {
            count,
            operator: operator.to_string(),
            sides: Sides::Invalid,
            int8,
        });
    }
    if sides_text == "any" {
        return Some(ParsedDice {
            count,
            operator: operator.to_string(),
            sides: Sides::Any,
            int8,
        });
    }
    if sides_text.len() > MAX_SIDES_DIGITS {
        return Some(ParsedDice {
            count,
            operator: operator.to_string(),
            sides: Sides::Invalid,
            int8,
        });
    }
    // 先行ゼロを除いた数値として 1 以上か（Python版は int 化して判定）
    let normalized = normalize_decimal(sides_text);
    if normalized == "0" {
        return Some(ParsedDice {
            count,
            operator: operator.to_string(),
            sides: Sides::Invalid,
            int8,
        });
    }
    Some(ParsedDice {
        count,
        operator: operator.to_string(),
        sides: Sides::Value(normalized),
        int8,
    })
}

fn split_leading_digits(s: &str) -> Option<(&str, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    Some(s.split_at(end))
}

/// 先行ゼロを落とした10進文字列にする。
pub fn normalize_decimal(s: &str) -> String {
    let t = s.trim_start_matches('0');
    if t.is_empty() {
        "0".to_string()
    } else {
        t.to_string()
    }
}

/// 10進文字列同士の比較（正規化済み前提）。
fn cmp_decimal(a: &str, b: &str) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// 1..=sides の一様乱数（10進文字列で返す）。sides は正規化済み・1以上。
pub fn roll_decimal<R: Rng>(sides: &str, rng: &mut R) -> String {
    if sides == "1" {
        return "1".to_string();
    }
    loop {
        // sides と同じ桁数の乱数を作り、sides 以下なら採用（棄却サンプリング）
        let digits = sides.len();
        let mut cand = String::with_capacity(digits);
        cand.push(rng.gen_range(1..=9).to_string().chars().next().unwrap());
        for _ in 1..digits {
            cand.push(rng.gen_range(0..=9).to_string().chars().next().unwrap());
        }
        if cmp_decimal(&cand, sides) != std::cmp::Ordering::Greater {
            return cand;
        }
    }
}

/// 10進文字列同士の加算。
pub fn add_decimal(a: &str, b: &str) -> String {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (a.len(), b.len());
    let mut carry = 0u8;
    let mut out = Vec::new();
    while i > 0 || j > 0 || carry > 0 {
        let da = if i > 0 {
            i -= 1;
            a[i] - b'0'
        } else {
            0
        };
        let db = if j > 0 {
            j -= 1;
            b[j] - b'0'
        } else {
            0
        };
        let s = da + db + carry;
        out.push(b'0' + s % 10);
        carry = s / 10;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// 10進文字列を8進文字列へ（Python版 `oct()` の "0o" 無し相当。本文表示用）。
pub fn decimal_to_octal(s: &str) -> String {
    let mut digits: Vec<u8> = s.bytes().map(|b| b - b'0').collect();
    let mut out = Vec::new();
    while !(digits.len() == 1 && digits[0] == 0) {
        let mut rem = 0u16;
        let mut next = Vec::with_capacity(digits.len());
        for &d in &digits {
            let cur = rem * 10 + d as u16;
            next.push((cur / 8) as u8);
            rem = cur % 8;
        }
        out.push(b'0' + rem as u8);
        let skip = next.iter().take_while(|&&d| d == 0).count();
        digits = next[skip.min(next.len() - 1)..].to_vec();
        if digits.is_empty() {
            digits = vec![0];
        }
    }
    if out.is_empty() {
        return "0".to_string();
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// `any` の上限 = 10^1000（Python版 MAX_SIDES）。
pub fn max_sides_decimal() -> String {
    let mut s = String::with_capacity(MAX_SIDES_DIGITS + 1);
    s.push('1');
    for _ in 0..MAX_SIDES_DIGITS {
        s.push('0');
    }
    s
}

/// ロール結果一式（表示側が使う）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollOutcome {
    pub notation_sides: String,
    pub rolls: Vec<String>,
    pub total: String,
    pub display_total: String,
}

pub fn execute_roll<R: Rng>(parsed: &ParsedDice, rng: &mut R) -> RollOutcome {
    let sides = match &parsed.sides {
        Sides::Value(v) => v.clone(),
        Sides::Any => roll_decimal(&max_sides_decimal(), rng),
        Sides::Invalid => unreachable!("invalid sides must be handled by caller"),
    };
    let mut rolls = Vec::new();
    let mut total = "0".to_string();
    for _ in 0..parsed.count {
        let r = roll_decimal(&sides, rng);
        total = add_decimal(&total, &r);
        rolls.push(r);
    }
    let display_total = if parsed.int8 {
        decimal_to_octal(&total)
    } else {
        total.clone()
    };
    RollOutcome {
        notation_sides: sides,
        rolls,
        total,
        display_total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn parse_basic() {
        let p = parse_dice_message("3d8").unwrap();
        assert_eq!(p.count, 3);
        assert_eq!(p.operator, "d");
        assert_eq!(p.sides, Sides::Value("8".into()));
        assert!(!p.int8);
    }

    #[test]
    fn parse_id_and_any_and_int8() {
        let p = parse_dice_message("4id7").unwrap();
        assert_eq!(p.operator, "id");
        let p = parse_dice_message("1dany").unwrap();
        assert_eq!(p.sides, Sides::Any);
        let p = parse_dice_message("2d6 int8").unwrap();
        assert!(p.int8);
    }

    #[test]
    fn parse_rejects() {
        assert!(parse_dice_message("hello").is_none());
        assert!(parse_dice_message("d6").is_none());
        assert!(parse_dice_message("2d6 foo").is_none());
        assert!(parse_dice_message("").is_none());
    }

    #[test]
    fn parse_invalid_ranges() {
        assert_eq!(parse_dice_message("0d6").unwrap().sides, Sides::Invalid);
        assert_eq!(parse_dice_message("101d6").unwrap().sides, Sides::Invalid);
        assert_eq!(parse_dice_message("1d0").unwrap().sides, Sides::Invalid);
        let big = format!("1d{}", "9".repeat(1001));
        assert_eq!(parse_dice_message(&big).unwrap().sides, Sides::Invalid);
        let ok = format!("1d{}", "9".repeat(1000));
        assert!(matches!(
            parse_dice_message(&ok).unwrap().sides,
            Sides::Value(_)
        ));
    }

    #[test]
    fn roll_within_range() {
        let mut r = rng();
        for _ in 0..200 {
            let v = roll_decimal("6", &mut r);
            assert!(("1"..="6").contains(&v.as_str()));
        }
        let mut r = rng();
        let v = roll_decimal("1000", &mut r);
        assert!(cmp_decimal(&v, "1000") != std::cmp::Ordering::Greater);
        assert!(cmp_decimal(&v, "1") != std::cmp::Ordering::Less);
    }

    #[test]
    fn add_and_octal() {
        assert_eq!(add_decimal("999", "1"), "1000");
        assert_eq!(add_decimal("0", "0"), "0");
        assert_eq!(decimal_to_octal("8"), "10");
        assert_eq!(decimal_to_octal("64"), "100");
        assert_eq!(decimal_to_octal("0"), "0");
    }

    #[test]
    fn execute_roll_total() {
        let p = parse_dice_message("3d6").unwrap();
        let mut r = rng();
        let out = execute_roll(&p, &mut r);
        assert_eq!(out.rolls.len(), 3);
        let sum: u64 = out.rolls.iter().map(|x| x.parse::<u64>().unwrap()).sum();
        assert_eq!(out.total, sum.to_string());
    }
}
