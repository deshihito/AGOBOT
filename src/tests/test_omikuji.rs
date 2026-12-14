//! おみくじのテスト。
//!
//! Discord に接続せず、次を確認する：
//! - 運勢の重み（合計100・境界の割り当て）
//! - 文面プールの網羅（全12ランク×和歌/総合/10項目）と吉凶の矛盾がないこと
//! - 日次固定（同日は同一結果・日付が変われば再抽選）
//! - トリガ条件（ja ギルドのみ・Bot/Webhook/DM では発動しない・クールダウン）
//! - 画像生成（想定サイズで生成できる・空でない）
//! - /general へのジャンル/アクション登録

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

fn __xlate_value_type_name(__v: &serde_json::Value) -> &'static str {
    match __v {
        serde_json::Value::Null => "NoneType",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(__n) => {
            if __n.is_f64() {
                "float"
            } else {
                "int"
            }
        }
        serde_json::Value::String(_) => "str",
        serde_json::Value::Array(_) => "list",
        serde_json::Value::Object(_) => "dict",
    }
}
fn __xlate_value_as_int(__v: &serde_json::Value) -> Option<i128> {
    match __v {
        serde_json::Value::Bool(__b) => Some(if *__b { 1 } else { 0 }),
        serde_json::Value::Number(__n) => __n
            .as_i64()
            .map(|__i| __i as i128)
            .or_else(|| __n.as_u64().map(|__u| __u as i128)),
        _ => None,
    }
}
fn __xlate_value_as_float(__v: &serde_json::Value) -> Option<f64> {
    match __v {
        serde_json::Value::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        serde_json::Value::Number(__n) => __n.as_f64(),
        _ => None,
    }
}
fn __xlate_value_from_int(__i: i128) -> serde_json::Value {
    if let Ok(__v) = i64::try_from(__i) {
        serde_json::Value::Number(__v.into())
    } else {
        __xlate_value_from_float(__i as f64)
    }
}
fn __xlate_value_from_float(__f: f64) -> serde_json::Value {
    serde_json::Number::from_f64(__f)
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null)
}
fn __xlate_value_unsupported(__op: &str, __a: &serde_json::Value, __b: &serde_json::Value) -> ! {
    __xlate_raise(
        "TypeError",
        format!(
            "unsupported operand type(s) for {}: '{}' and '{}'",
            __op,
            __xlate_value_type_name(__a),
            __xlate_value_type_name(__b)
        ),
    )
}
fn __xlate_value_binop(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> serde_json::Value {
    use serde_json::Value as V;
    // Sequence concatenation / repeat and dict union.
    match (__op, __a, __b) {
        ("+", V::String(__x), V::String(__y)) => {
            return V::String(format!("{}{}", __x, __y));
        }
        ("+", V::String(_), _) => __xlate_raise(
            "TypeError",
            format!(
                "can only concatenate str (not \"{}\") to str",
                __xlate_value_type_name(__b)
            ),
        ),
        ("+", V::Array(__x), V::Array(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return V::Array(__out);
        }
        ("+", V::Array(_), _) => __xlate_raise(
            "TypeError",
            format!(
                "can only concatenate list (not \"{}\") to list",
                __xlate_value_type_name(__b)
            ),
        ),
        ("|", V::Object(__x), V::Object(__y)) => {
            let mut __out = __x.clone();
            for (__k, __v) in __y {
                __out.insert(__k.clone(), __v.clone());
            }
            return V::Object(__out);
        }
        ("%", V::String(__fmt), _) => {
            return V::String(__xlate_value_percent_format(__fmt, __b));
        }
        _ => {}
    }
    if __op == "*" {
        // Sequence repeat: str/list times int, either order.
        let __seq: Option<(&V, &V)> = match (__a, __b) {
            (V::String(_), _) | (V::Array(_), _) => Some((__a, __b)),
            (_, V::String(_)) | (_, V::Array(_)) => Some((__b, __a)),
            _ => None,
        };
        if let Some((__s, __n)) = __seq {
            let Some(__count) = __xlate_value_as_int(__n) else {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "can't multiply sequence by non-int of type '{}'",
                        __xlate_value_type_name(__n)
                    ),
                );
            };
            let __count = __count.max(0) as usize;
            return match __s {
                V::String(__x) => V::String(__x.repeat(__count)),
                V::Array(__x) => {
                    let mut __out = Vec::new();
                    for _ in 0..__count {
                        __out.extend(__x.iter().cloned());
                    }
                    V::Array(__out)
                }
                _ => unreachable!(),
            };
        }
    }
    // Numeric operations.  bool is an int subclass.
    let __ai = __xlate_value_as_int(__a);
    let __bi = __xlate_value_as_int(__b);
    if let (Some(__x), Some(__y)) = (__ai, __bi) {
        match __op {
            "+" => return __xlate_value_from_int(__x + __y),
            "-" => return __xlate_value_from_int(__x - __y),
            "*" => return __xlate_value_from_int(__x * __y),
            "/" => {
                if __y == 0 {
                    __xlate_raise("ZeroDivisionError", "division by zero".to_string());
                }
                return __xlate_value_from_float(__x as f64 / __y as f64);
            }
            "//" => {
                if __y == 0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "integer division or modulo by zero".to_string(),
                    );
                }
                let __q = __x / __y;
                let __r = __x % __y;
                return __xlate_value_from_int(if __r != 0 && ((__x < 0) != (__y < 0)) {
                    __q - 1
                } else {
                    __q
                });
            }
            "%" => {
                if __y == 0 {
                    __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
                }
                let __r = __x % __y;
                return __xlate_value_from_int(if __r != 0 && ((__r < 0) != (__y < 0)) {
                    __r + __y
                } else {
                    __r
                });
            }
            "**" => {
                if __y >= 0 {
                    if __y <= 127 {
                        if let Some(__v) = __x.checked_pow(__y as u32) {
                            return __xlate_value_from_int(__v);
                        }
                    }
                    return __xlate_value_from_float((__x as f64).powf(__y as f64));
                }
                if __x == 0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                return __xlate_value_from_float((__x as f64).powf(__y as f64));
            }
            "<<" | ">>" => {
                if __y < 0 {
                    __xlate_raise("ValueError", "negative shift count".to_string());
                }
                if __y >= 127 {
                    return __xlate_value_from_float(if __op == "<<" {
                        (__x as f64) * (2f64).powf(__y as f64)
                    } else if __x < 0 {
                        -1.0
                    } else {
                        0.0
                    });
                }
                return __xlate_value_from_int(if __op == "<<" { __x << __y } else { __x >> __y });
            }
            "&" => return __xlate_value_from_int(__x & __y),
            "|" => return __xlate_value_from_int(__x | __y),
            "^" => return __xlate_value_from_int(__x ^ __y),
            _ => {}
        }
    }
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        match __op {
            "+" => return __xlate_value_from_float(__x + __y),
            "-" => return __xlate_value_from_float(__x - __y),
            "*" => return __xlate_value_from_float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float division by zero".to_string());
                }
                return __xlate_value_from_float(__x / __y);
            }
            "//" => {
                if __y == 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float floor division by zero".to_string(),
                    );
                }
                return __xlate_value_from_float((__x / __y).floor());
            }
            "%" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float modulo".to_string());
                }
                let __r = __x % __y;
                return __xlate_value_from_float(if __r != 0.0 && ((__r < 0.0) != (__y < 0.0)) {
                    __r + __y
                } else {
                    __r
                });
            }
            "**" => {
                if __x == 0.0 && __y < 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                if __x < 0.0 && __y.fract() != 0.0 {
                    __xlate_raise(
                        "ValueError",
                        "negative number cannot be raised to a fractional power".to_string(),
                    );
                }
                return __xlate_value_from_float(__x.powf(__y));
            }
            _ => {}
        }
    }
    __xlate_value_unsupported(__op, __a, __b)
}
fn __xlate_value_unary(__op: &str, __a: &serde_json::Value) -> serde_json::Value {
    match __op {
        "-" | "+" => {
            if let Some(__i) = __xlate_value_as_int(__a) {
                return __xlate_value_from_int(if __op == "-" { -__i } else { __i });
            }
            if let Some(__f) = __xlate_value_as_float(__a) {
                return __xlate_value_from_float(if __op == "-" { -__f } else { __f });
            }
        }
        "~" => {
            if let Some(__i) = __xlate_value_as_int(__a) {
                return __xlate_value_from_int(!__i);
            }
        }
        _ => {}
    }
    __xlate_raise(
        "TypeError",
        format!(
            "bad operand type for unary {}: '{}'",
            __op,
            __xlate_value_type_name(__a)
        ),
    )
}
fn __xlate_value_eq(__a: &serde_json::Value, __b: &serde_json::Value) -> bool {
    use serde_json::Value as V;
    // Numbers compare across int/float/bool.
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        if let (Some(__i), Some(__j)) = (__xlate_value_as_int(__a), __xlate_value_as_int(__b)) {
            return __i == __j;
        }
        return __x == __y;
    }
    match (__a, __b) {
        (V::Null, V::Null) => true,
        (V::String(__x), V::String(__y)) => __x == __y,
        (V::Array(__x), V::Array(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __v)| __xlate_value_eq(__u, __v))
        }
        (V::Object(__x), V::Object(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|(__k, __v)| __y.get(__k).is_some_and(|__w| __xlate_value_eq(__v, __w)))
        }
        _ => false,
    }
}
fn __xlate_value_order(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> Option<std::cmp::Ordering> {
    use serde_json::Value as V;
    if let (Some(__x), Some(__y)) = (__xlate_value_as_int(__a), __xlate_value_as_int(__b)) {
        return Some(__x.cmp(&__y));
    }
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        return __x.partial_cmp(&__y);
    }
    match (__a, __b) {
        (V::String(__x), V::String(__y)) => Some(__x.cmp(__y)),
        (V::Array(__x), V::Array(__y)) => {
            for (__u, __v) in __x.iter().zip(__y.iter()) {
                if !__xlate_value_eq(__u, __v) {
                    return __xlate_value_order(__op, __u, __v);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => None,
    }
}
fn __xlate_value_compare(__op: &str, __a: &serde_json::Value, __b: &serde_json::Value) -> bool {
    use serde_json::Value as V;
    match __op {
        "==" => return __xlate_value_eq(__a, __b),
        "!=" => return !__xlate_value_eq(__a, __b),
        "is" | "is-not" | "is not" => {
            // Only the singletons are identity-provable in
            // the Value model; callers restrict to those.
            let __same = matches!(
                (__a, __b),
                (V::Null, V::Null)
                    | (V::Bool(true), V::Bool(true))
                    | (V::Bool(false), V::Bool(false))
            );
            return if __op == "is" { __same } else { !__same };
        }
        "in" | "not-in" | "not in" => {
            let __found = match __b {
                V::Object(__o) => match __a {
                    V::String(__k) => __o.contains_key(__k),
                    _ => false,
                },
                V::Array(__xs) => __xs.iter().any(|__x| __xlate_value_eq(__a, __x)),
                V::String(__s) => match __a {
                    V::String(__needle) => __s.contains(__needle.as_str()),
                    _ => __xlate_raise(
                        "TypeError",
                        format!(
                            "'in <string>' requires string as left operand, not {}",
                            __xlate_value_type_name(__a)
                        ),
                    ),
                },
                _ => __xlate_raise(
                    "TypeError",
                    format!(
                        "argument of type '{}' is not iterable",
                        __xlate_value_type_name(__b)
                    ),
                ),
            };
            return if __op == "in" { __found } else { !__found };
        }
        _ => {}
    }
    match __xlate_value_order(__op, __a, __b) {
        Some(__ord) => match __op {
            "<" => __ord == std::cmp::Ordering::Less,
            "<=" => __ord != std::cmp::Ordering::Greater,
            ">" => __ord == std::cmp::Ordering::Greater,
            ">=" => __ord != std::cmp::Ordering::Less,
            _ => unreachable!(),
        },
        None => __xlate_raise(
            "TypeError",
            format!(
                "'{}' not supported between instances of '{}' and '{}'",
                __op,
                __xlate_value_type_name(__a),
                __xlate_value_type_name(__b)
            ),
        ),
    }
}
fn __xlate_value_delete(__v: &mut serde_json::Value, __key: &serde_json::Value) {
    use serde_json::Value as V;
    match __v {
        V::Object(__o) => match __key {
            V::String(__k) => {
                if __o.shift_remove(__k).is_none() {
                    __xlate_raise("KeyError", format!("'{}'", __k));
                }
            }
            V::Array(_) => __xlate_raise("TypeError", "unhashable type: 'list'".to_string()),
            V::Object(_) => __xlate_raise("TypeError", "unhashable type: 'dict'".to_string()),
            _ => {
                // JSON object keys are strings; a non-string
                // key cannot be present.
                __xlate_raise(
                    "KeyError",
                    match __key {
                        V::Null => "None".to_string(),
                        V::Bool(__b) => if *__b { "True" } else { "False" }.to_string(),
                        V::Number(__n) => __n.to_string(),
                        _ => unreachable!(),
                    },
                );
            }
        },
        V::Array(__xs) => {
            let Some(__i) = __xlate_value_as_int(__key) else {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "list indices must be integers or slices, not {}",
                        __xlate_value_type_name(__key)
                    ),
                );
            };
            let __n = __xs.len() as i128;
            let __j = if __i < 0 { __i + __n } else { __i };
            if __j < 0 || __j >= __n {
                __xlate_raise(
                    "IndexError",
                    "list assignment index out of range".to_string(),
                );
            }
            __xs.remove(__j as usize);
        }
        _ => __xlate_raise(
            "TypeError",
            format!(
                "'{}' object doesn't support item deletion",
                __xlate_value_type_name(__v)
            ),
        ),
    }
}
fn __xlate_pyformat_value(__v: &serde_json::Value, __spec: &str) -> String {
    use serde_json::Value as V;
    match __v {
        V::Bool(__b) => __xlate_pyformat_i64(if *__b { 1 } else { 0 }, __spec),
        V::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __xlate_pyformat_i64(__i, __spec)
            } else if let Some(__u) = __n.as_u64() {
                __xlate_pyformat_i64(__u as i64, __spec)
            } else {
                __xlate_pyformat_f64(__n.as_f64().unwrap_or(0.0), __spec)
            }
        }
        V::String(__s) => {
            if __spec.contains(',') {
                __xlate_raise("ValueError", "Cannot specify ',' with 's'.".to_string());
            }
            __xlate_pyformat_str(__s, __spec)
        }
        _ => __xlate_raise(
            "TypeError",
            format!(
                "unsupported format string passed to {}.__format__",
                __xlate_value_type_name(__v)
            ),
        ),
    }
}
fn __xlate_value_percent_format(__fmt: &str, __arg: &serde_json::Value) -> String {
    use serde_json::Value as V;
    // CPython printf-style formatting over the Value model:
    // %s/%r/%d/%i/%f/%g/%e/%x/%X/%o/%c/%% with flags, width
    // and precision, positional tuple (Array) or mapping
    // (Object) arguments.
    let __args: Vec<V> = match __arg {
        V::Array(__xs) => __xs.clone(),
        _ => vec![__arg.clone()],
    };
    let __chars: Vec<char> = __fmt.chars().collect();
    let mut __out = String::new();
    let mut __i = 0usize;
    let mut __next = 0usize;
    let mut __used_mapping = false;
    while __i < __chars.len() {
        if __chars[__i] != '%' {
            __out.push(__chars[__i]);
            __i += 1;
            continue;
        }
        let __start = __i;
        __i += 1;
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        if __chars[__i] == '%' {
            __out.push('%');
            __i += 1;
            continue;
        }
        let mut __key: Option<String> = None;
        if __chars[__i] == '(' {
            let mut __k = String::new();
            __i += 1;
            while __i < __chars.len() && __chars[__i] != ')' {
                __k.push(__chars[__i]);
                __i += 1;
            }
            if __i >= __chars.len() {
                __xlate_raise("ValueError", "incomplete format key".to_string());
            }
            __i += 1;
            __used_mapping = true;
            __key = Some(__k);
        }
        let mut __flags = String::new();
        while __i < __chars.len() && matches!(__chars[__i], '#' | '0' | '-' | ' ' | '+') {
            __flags.push(__chars[__i]);
            __i += 1;
        }
        let mut __width = String::new();
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __width.push(__chars[__i]);
            __i += 1;
        }
        let mut __prec: Option<String> = None;
        if __i < __chars.len() && __chars[__i] == '.' {
            __i += 1;
            let mut __p = String::new();
            while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                __p.push(__chars[__i]);
                __i += 1;
            }
            __prec = Some(__p);
        }
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        let __ty = __chars[__i];
        __i += 1;
        if !matches!(
            __ty,
            's' | 'r'
                | 'd'
                | 'i'
                | 'u'
                | 'f'
                | 'F'
                | 'g'
                | 'G'
                | 'e'
                | 'E'
                | 'x'
                | 'X'
                | 'o'
                | 'c'
                | 'a'
        ) {
            __xlate_raise(
                "ValueError",
                format!(
                    "unsupported format character '{}' (0x{:x}) at index {}",
                    __ty,
                    __ty as u32,
                    __start + 1
                ),
            );
        }
        let __val: V = if let Some(__k) = &__key {
            match __arg {
                V::Object(__o) => match __o.get(__k) {
                    Some(__v) => __v.clone(),
                    None => __xlate_raise("KeyError", format!("'{}'", __k)),
                },
                _ => __xlate_raise("TypeError", "format requires a mapping".to_string()),
            }
        } else {
            if __next >= __args.len() {
                __xlate_raise(
                    "TypeError",
                    "not enough arguments for format string".to_string(),
                );
            }
            let __v = __args[__next].clone();
            __next += 1;
            __v
        };
        // Translate to a format-spec for the pyformat helpers.
        let __align_left = __flags.contains('-');
        let __zero = __flags.contains('0') && !__align_left;
        let __sign = if __flags.contains('+') {
            "+"
        } else if __flags.contains(' ') {
            " "
        } else {
            ""
        };
        let __body = match __ty {
            's' | 'r' | 'a' => {
                let __text = __xlate_value_str(&__val);
                let __text = match __prec {
                    Some(__p) => {
                        let __n: usize = __p.parse().unwrap_or(0);
                        __text.chars().take(__n).collect::<String>()
                    }
                    None => __text,
                };
                let __spec = format!("{}{}{}", if __align_left { "<" } else { ">" }, __width, "");
                __xlate_pyformat_str(&__text, &__spec)
            }
            'c' => {
                let __ch = match &__val {
                    V::String(__s) if __s.chars().count() == 1 => __s.chars().next().unwrap(),
                    _ => match __xlate_value_as_int(&__val) {
                        Some(__n) => char::from_u32(__n as u32).unwrap_or('\u{fffd}'),
                        None => __xlate_raise("TypeError", "%c requires int or char".to_string()),
                    },
                };
                let __spec = format!("{}{}", if __align_left { "<" } else { ">" }, __width);
                __xlate_pyformat_str(&__ch.to_string(), &__spec)
            }
            'd' | 'i' | 'u' => {
                let Some(__n) = __xlate_value_as_int(&__val)
                    .or_else(|| __xlate_value_as_float(&__val).map(|__f| __f as i128))
                else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "%{} format: a real number is required, not {}",
                            __ty,
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __spec = format!(
                    "{}{}{}{}{}d",
                    if __align_left { "<" } else { "" },
                    __sign,
                    if __zero { "0" } else { "" },
                    __width,
                    __prec.map(|__p| format!(".{}", __p)).unwrap_or_default()
                );
                __xlate_pyformat_i64(__n as i64, &__spec)
            }
            'x' | 'X' | 'o' => {
                let Some(__n) = __xlate_value_as_int(&__val) else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "%{} format: an integer is required, not {}",
                            __ty,
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __digits = if __ty == 'o' {
                    format!("{:o}", __n)
                } else if __ty == 'x' {
                    format!("{:x}", __n)
                } else {
                    format!("{:X}", __n)
                };
                let __prefix = if __flags.contains('#') {
                    match __ty {
                        'o' => "0o",
                        'x' => "0x",
                        _ => "0X",
                    }
                } else {
                    ""
                };
                let __spec = format!(
                    "{}{}{}",
                    if __align_left { "<" } else { ">" },
                    if __zero { "0" } else { "" },
                    __width
                );
                // Zero padding goes after the prefix in CPython;
                // the pad helper handles sign only, so pad the
                // digit part and re-attach the prefix.
                if __zero && !__width.is_empty() {
                    let __w: usize = __width.parse().unwrap_or(0);
                    let __inner = __w.saturating_sub(__prefix.len());
                    let __spec2 = format!("0{}d", __inner);
                    let __padded =
                        __xlate_pyformat_i64(__digits.parse::<i64>().unwrap_or(0), &__spec2);
                    // __digits may contain a-f; re-pad manually.
                    let __padded = if __digits.chars().all(|__c| __c.is_ascii_digit()) {
                        __padded
                    } else if __digits.len() < __inner {
                        format!("{}{}", "0".repeat(__inner - __digits.len()), __digits)
                    } else {
                        __digits.clone()
                    };
                    format!("{}{}", __prefix, __padded)
                } else {
                    __xlate_pyformat_str(&format!("{}{}", __prefix, __digits), &__spec)
                }
            }
            _ => {
                let Some(__f) = __xlate_value_as_float(&__val) else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "must be real number, not {}",
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __spec = format!(
                    "{}{}{}{}{}{}",
                    if __align_left { "<" } else { "" },
                    __sign,
                    if __zero { "0" } else { "" },
                    __width,
                    __prec
                        .map(|__p| format!(".{}", __p))
                        .unwrap_or_else(|| ".6".to_string()),
                    __ty
                );
                __xlate_pyformat_f64(__f, &__spec)
            }
        };
        __out.push_str(&__body);
    }
    if !__used_mapping && __next < __args.len() && matches!(__arg, V::Array(_)) {
        __xlate_raise(
            "TypeError",
            "not all arguments converted during string formatting".to_string(),
        );
    }
    __out
}
fn __xlate_value_str(__v: &serde_json::Value) -> String {
    use serde_json::Value as V;
    match __v {
        V::Null => "None".to_string(),
        V::Bool(__b) => if *__b { "True" } else { "False" }.to_string(),
        V::Number(__n) => {
            if let Some(__f) = __n.as_f64().filter(|_| __n.is_f64()) {
                __xlate_fmt_f64(__f)
            } else {
                __n.to_string()
            }
        }
        V::String(__s) => __s.clone(),
        V::Array(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_value_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        V::Object(__o) => format!(
            "{{{}}}",
            __o.iter()
                .map(|(__k, __x)| format!(
                    "{}: {}",
                    __xlate_value_repr(&V::String(__k.clone())),
                    __xlate_value_repr(__x)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
fn __xlate_value_repr(__v: &serde_json::Value) -> String {
    use serde_json::Value as V;
    match __v {
        V::String(__s) => {
            let mut __out = String::from("'");
            for __c in __s.chars() {
                match __c {
                    '\\' => __out.push_str("\\\\"),
                    '\'' => __out.push_str("\\'"),
                    '\n' => __out.push_str("\\n"),
                    '\r' => __out.push_str("\\r"),
                    '\t' => __out.push_str("\\t"),
                    _ => __out.push(__c),
                }
            }
            __out.push('\'');
            __out
        }
        _ => __xlate_value_str(__v),
    }
}

fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

#[allow(dead_code)]
type __XlateTempFileText = __XlateTempFile;
#[allow(dead_code)]
type __XlateTempFileBin = __XlateTempFile;
#[allow(dead_code)]
fn __xlate_temp_candidate(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> std::path::PathBuf {
    static __SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let __base = match __dir {
        Some(__d) => std::path::PathBuf::from(__d),
        None => std::env::temp_dir(),
    };
    let __prefix = __prefix.unwrap_or("tmp");
    let __suffix = __suffix.unwrap_or("");
    // CPython draws 8 chars from "abcdefghijklmnopqrstuvwxyz0123456789_"
    // via Random; the exact sequence is not part of the contract.
    let __n = __SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let __ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|__d| __d.as_nanos())
        .unwrap_or(0);
    let mut __x =
        (__ns as u64) ^ ((std::process::id() as u64) << 32) ^ __n.wrapping_mul(0x9e3779b97f4a7c15);
    const __CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let mut __rand = String::with_capacity(8);
    for _ in 0..8 {
        // xorshift64*
        __x ^= __x >> 12;
        __x ^= __x << 25;
        __x ^= __x >> 27;
        let __v = __x.wrapping_mul(0x2545f4914f6cdd1d);
        __rand.push(__CHARS[((__v >> 59) as usize) % __CHARS.len()] as char);
    }
    __base.join(format!("{}{}{}", __prefix, __rand, __suffix))
}
#[allow(dead_code)]
fn __xlate_os_error(__e: &std::io::Error, __path: &std::path::Path) -> ! {
    let __kind = match __e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::AlreadyExists => "FileExistsError",
        _ => "OSError",
    };
    let __errno = __e.raw_os_error().unwrap_or(0);
    __xlate_raise(
        __kind,
        format!(
            "[Errno {}] {}: '{}'",
            __errno,
            __e.to_string().split(" (os error").next().unwrap_or(""),
            __path.display()
        ),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp_args(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> String {
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        match std::fs::create_dir(&__p) {
            Ok(()) => return __p.to_string_lossy().into_owned(),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary directory name found".to_string(),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp() -> String {
    __xlate_mkdtemp_args(None, None, None)
}
#[allow(dead_code)]
fn __xlate_mkstemp(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
    __text: bool,
) -> (i64, String) {
    let _ = __text;
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                #[cfg(unix)]
                {
                    use std::os::unix::io::IntoRawFd;
                    return (__f.into_raw_fd() as i64, __p.to_string_lossy().into_owned());
                }
                #[cfg(not(unix))]
                {
                    let _ = __f;
                    return (0, __p.to_string_lossy().into_owned());
                }
            }
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary file name found".to_string(),
    )
}
#[allow(dead_code)]
struct __XlateTempDirInner {
    name: String,
    ignore_cleanup_errors: bool,
    delete: bool,
    cleaned: bool,
}
impl __XlateTempDirInner {
    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        match std::fs::remove_dir_all(&self.name) {
            Ok(()) => {}
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {}
            Err(__e) => {
                if !self.ignore_cleanup_errors {
                    let __p = std::path::PathBuf::from(&self.name);
                    __xlate_os_error(&__e, &__p);
                }
            }
        }
    }
}
impl Drop for __XlateTempDirInner {
    fn drop(&mut self) {
        if self.delete {
            // Finalizer: CPython warns on failure; never raise here.
            let __ignore = self.ignore_cleanup_errors;
            self.ignore_cleanup_errors = true;
            let _ = __ignore;
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempDir {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempDirInner>>,
}
impl std::fmt::Debug for __XlateTempDir {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TemporaryDirectory '{}'>", self.inner.borrow().name)
    }
}
impl __XlateTempDir {
    fn new(
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __ignore_cleanup_errors: bool,
        __delete: bool,
    ) -> Self {
        let __name = __xlate_mkdtemp_args(__suffix, __prefix, __dir);
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempDirInner {
                name: __name,
                ignore_cleanup_errors: __ignore_cleanup_errors,
                delete: __delete,
                cleaned: false,
            })),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn cleanup(&self) {
        self.inner.borrow_mut().cleanup();
    }
    fn enter(&self) -> String {
        self.name()
    }
    fn exit(&self) {
        if self.inner.borrow().delete {
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
struct __XlateTempFileInner {
    name: String,
    file: Option<std::fs::File>,
    delete: bool,
    delete_on_close: bool,
    closed: bool,
    text: bool,
}
impl __XlateTempFileInner {
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.file = None;
        if self.delete && self.delete_on_close && !self.name.is_empty() {
            let _ = std::fs::remove_file(&self.name);
        }
    }
    fn check_open(&self) {
        if self.closed {
            __xlate_raise("ValueError", "I/O operation on closed file.".to_string());
        }
    }
}
impl Drop for __XlateTempFileInner {
    fn drop(&mut self) {
        let __was_closed = self.closed;
        self.file = None;
        if self.delete && !self.name.is_empty() {
            // delete=True unlinks at finalization even when
            // delete_on_close=False kept it past close().
            let _ = __was_closed;
            let _ = std::fs::remove_file(&self.name);
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempFile {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempFileInner>>,
}
impl std::fmt::Debug for __XlateTempFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.inner.borrow();
        if __b.name.is_empty() {
            write!(__f, "<_io.BufferedRandom>")
        } else {
            write!(__f, "<_io.TextIOWrapper name='{}'>", __b.name)
        }
    }
}
impl __XlateTempFile {
    fn named(
        __mode: &str,
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __delete: bool,
        __delete_on_close: bool,
    ) -> Self {
        let __text = !__mode.contains('b');
        for _ in 0..128 {
            let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
            let mut __opts = std::fs::OpenOptions::new();
            __opts.read(true).write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                __opts.mode(0o600);
            }
            match __opts.open(&__p) {
                Ok(__f) => {
                    return Self {
                        inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                            name: __p.to_string_lossy().into_owned(),
                            file: Some(__f),
                            delete: __delete,
                            delete_on_close: __delete_on_close,
                            closed: false,
                            text: __text,
                        })),
                    };
                }
                Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(__e) => __xlate_os_error(&__e, &__p),
            }
        }
        __xlate_raise(
            "FileExistsError",
            "No usable temporary file name found".to_string(),
        )
    }
    fn anonymous(__mode: &str) -> Self {
        // TemporaryFile: unlinked immediately on POSIX.
        let __text = !__mode.contains('b');
        let __p = __xlate_temp_candidate(None, None, None);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                let _ = std::fs::remove_file(&__p);
                Self {
                    inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                        name: String::new(),
                        file: Some(__f),
                        delete: false,
                        delete_on_close: true,
                        closed: false,
                        text: __text,
                    })),
                }
            }
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn closed(&self) -> bool {
        self.inner.borrow().closed
    }
    fn close(&self) {
        self.inner.borrow_mut().close();
    }
    fn write_text(&self, __s: &str) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__s.as_bytes()) {
            Ok(()) => __s.chars().count() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn write_bytes(&self, __data: &[u8]) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__data) {
            Ok(()) => __data.len() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_bytes(&self, __n: i64) -> Vec<u8> {
        use std::io::Read;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let mut __buf = Vec::new();
        let __res = if __n < 0 {
            __f.read_to_end(&mut __buf)
        } else {
            __f.take(__n as u64).read_to_end(&mut __buf)
        };
        match __res {
            Ok(_) => __buf,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_text(&self, __n: i64) -> String {
        // Character-count read for text mode; partial for
        // newline translation (universal newlines not modelled).
        let __bytes = if __n < 0 {
            self.read_bytes(-1)
        } else {
            let __pos = self.tell();
            let __all = self.read_bytes(-1);
            let __s = String::from_utf8_lossy(&__all).into_owned();
            let __taken: String = __s.chars().take(__n as usize).collect();
            let __adv = __taken.len() as i64;
            self.seek(__pos + __adv, 0);
            return __taken;
        };
        String::from_utf8_lossy(&__bytes).into_owned()
    }
    fn seek(&self, __pos: i64, __whence: i64) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let __from = match __whence {
            0 => SeekFrom::Start(if __pos < 0 {
                __xlate_raise("ValueError", "negative seek position".to_string())
            } else {
                __pos as u64
            }),
            1 => SeekFrom::Current(__pos),
            2 => SeekFrom::End(__pos),
            _ => __xlate_raise("ValueError", "invalid whence".to_string()),
        };
        match __f.seek(__from) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn tell(&self) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        match __b.file.as_mut().unwrap().seek(SeekFrom::Current(0)) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn flush(&self) {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let _ = __b.file.as_mut().unwrap().flush();
    }
    fn fileno(&self) -> i64 {
        let __b = self.inner.borrow();
        __b.check_open();
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            __b.file.as_ref().unwrap().as_raw_fd() as i64
        }
        #[cfg(not(unix))]
        {
            0
        }
    }
    fn truncate(&self, __size: Option<i64>) -> i64 {
        let __target = match __size {
            Some(__s) => {
                if __s < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                __s
            }
            None => self.tell(),
        };
        let __b = self.inner.borrow();
        __b.check_open();
        match __b.file.as_ref().unwrap().set_len(__target as u64) {
            Ok(()) => __target,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
}

fn __xlate_normpath<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}
fn __xlate_group_digits(__int_part: &str, __sep: char) -> String {
    let __neg = __int_part.starts_with('-');
    let __digits = if __neg { &__int_part[1..] } else { __int_part };
    let mut __out = String::new();
    if __neg {
        __out.push('-');
    }
    for (__i, __c) in __digits.chars().enumerate() {
        if __i > 0 && (__digits.len() - __i) % 3 == 0 {
            __out.push(__sep);
        }
        __out.push(__c);
    }
    __out
}
struct __XlateSpec {
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    zero: bool,
    width: usize,
    grouping: Option<char>,
    precision: Option<usize>,
    ty: Option<char>,
}
fn __xlate_parse_spec(__spec: &str) -> __XlateSpec {
    let __chars: Vec<char> = __spec.chars().collect();
    let mut __i = 0usize;
    let mut __fill = ' ';
    let mut __align = None;
    if __chars.len() >= 2 && matches!(__chars[1], '<' | '>' | '=' | '^') {
        __fill = __chars[0];
        __align = Some(__chars[1]);
        __i = 2;
    } else if !__chars.is_empty() && matches!(__chars[0], '<' | '>' | '=' | '^') {
        __align = Some(__chars[0]);
        __i = 1;
    }
    let mut __sign = None;
    if __i < __chars.len() && matches!(__chars[__i], '+' | '-' | ' ') {
        __sign = Some(__chars[__i]);
        __i += 1;
    }
    if __i < __chars.len() && __chars[__i] == '#' {
        __i += 1;
    }
    let mut __zero = false;
    if __i < __chars.len() && __chars[__i] == '0' {
        __zero = true;
        __i += 1;
    }
    let mut __width = 0usize;
    while __i < __chars.len() && __chars[__i].is_ascii_digit() {
        __width = __width * 10 + (__chars[__i] as usize - '0' as usize);
        __i += 1;
    }
    let mut __grouping = None;
    if __i < __chars.len() && matches!(__chars[__i], ',' | '_') {
        __grouping = Some(__chars[__i]);
        __i += 1;
    }
    let mut __precision = None;
    if __i < __chars.len() && __chars[__i] == '.' {
        __i += 1;
        let mut __p = 0usize;
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __p = __p * 10 + (__chars[__i] as usize - '0' as usize);
            __i += 1;
        }
        __precision = Some(__p);
    }
    let __ty = if __i < __chars.len() {
        Some(__chars[__i])
    } else {
        None
    };
    __XlateSpec {
        fill: __fill,
        align: __align,
        sign: __sign,
        zero: __zero,
        width: __width,
        grouping: __grouping,
        precision: __precision,
        ty: __ty,
    }
}
fn __xlate_pad_spec(__body: String, __sp: &__XlateSpec, __numeric: bool) -> String {
    let __len = __body.chars().count();
    if __sp.width <= __len {
        return __body;
    }
    let __pad = __sp.width - __len;
    let __align = __sp.align.unwrap_or(if __numeric { '>' } else { '<' });
    if __sp.zero && __sp.align.is_none() && __numeric {
        let __sign_len =
            if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                1
            } else {
                0
            };
        return format!(
            "{}{}{}",
            &__body[..__sign_len],
            "0".repeat(__pad),
            &__body[__sign_len..]
        );
    }
    match __align {
        '<' => format!("{}{}", __body, __sp.fill.to_string().repeat(__pad)),
        '^' => {
            let __left = __pad / 2;
            format!(
                "{}{}{}",
                __sp.fill.to_string().repeat(__left),
                __body,
                __sp.fill.to_string().repeat(__pad - __left)
            )
        }
        '=' if __numeric => {
            let __sign_len =
                if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                    1
                } else {
                    0
                };
            format!(
                "{}{}{}",
                &__body[..__sign_len],
                __sp.fill.to_string().repeat(__pad),
                &__body[__sign_len..]
            )
        }
        _ => format!("{}{}", __sp.fill.to_string().repeat(__pad), __body),
    }
}
fn __xlate_apply_sign(__body: String, __neg: bool, __sp: &__XlateSpec) -> String {
    if __neg {
        format!("-{}", __body)
    } else {
        match __sp.sign {
            Some('+') => format!("+{}", __body),
            Some(' ') => format!(" {}", __body),
            _ => __body,
        }
    }
}
fn __xlate_group_body(__body: &str, __sp: &__XlateSpec) -> String {
    if let Some(__sep) = __sp.grouping {
        let (__int, __rest) = match __body.find('.') {
            Some(__p) => (&__body[..__p], &__body[__p..]),
            None => (__body, ""),
        };
        format!("{}{}", __xlate_group_digits(__int, __sep), __rest)
    } else {
        __body.to_string()
    }
}
fn __xlate_pyformat_f64(__v: f64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('g');
    if __v.is_nan() {
        let __body = if __ty.is_uppercase() { "NAN" } else { "nan" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    if __v.is_infinite() {
        let __body = if __ty.is_uppercase() { "INF" } else { "inf" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    let __neg = __v.is_sign_negative();
    let __a = __v.abs();
    let __body = match __ty {
        'f' | 'F' => {
            let __p = __sp.precision.unwrap_or(6);
            __xlate_group_body(&format!("{:.*}", __p, __a), &__sp)
        }
        '%' => {
            let __p = __sp.precision.unwrap_or(6);
            format!(
                "{}%",
                __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp)
            )
        }
        'e' | 'E' => {
            let __p = __sp.precision.unwrap_or(6);
            let __raw = format!("{:.*e}", __p, __a);
            let (__mant, __exp) = __raw.split_once('e').unwrap();
            let __exp: i32 = __exp.parse().unwrap_or(0);
            format!(
                "{}{}{}{:02}",
                __mant,
                if __ty == 'E' { 'E' } else { 'e' },
                if __exp < 0 { '-' } else { '+' },
                __exp.abs()
            )
        }
        _ => {
            // 'g' / 'G' / default
            let __p = __sp.precision.unwrap_or(6).max(1);
            if __a == 0.0 {
                "0".to_string()
            } else {
                let __exp = __a.log10().floor() as i32;
                if __exp < -4 || __exp >= __p as i32 {
                    let __raw = format!("{:.*e}", __p - 1, __a);
                    let (__mant, __e) = __raw.split_once('e').unwrap();
                    let __mant = __mant.trim_end_matches('0').trim_end_matches('.');
                    let __e: i32 = __e.parse().unwrap_or(0);
                    format!(
                        "{}{}{}{:02}",
                        __mant,
                        if __ty == 'G' { 'E' } else { 'e' },
                        if __e < 0 { '-' } else { '+' },
                        __e.abs()
                    )
                } else {
                    let __dec = (__p as i32 - 1 - __exp).max(0) as usize;
                    let __raw = format!("{:.*}", __dec, __a);
                    let __trimmed = if __raw.contains('.') {
                        __raw
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    } else {
                        __raw
                    };
                    __xlate_group_body(&__trimmed, &__sp)
                }
            }
        }
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_i64(__v: i64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('d');
    if matches!(__ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') {
        return __xlate_pyformat_f64(__v as f64, __spec);
    }
    let __neg = __v < 0;
    let __a = (__v as i128).unsigned_abs() as u64;
    let __body = match __ty {
        'x' => format!("{:x}", __a),
        'X' => format!("{:X}", __a),
        'o' => format!("{:o}", __a),
        'b' => format!("{:b}", __a),
        'c' => char::from_u32(__a as u32)
            .map(|__c| __c.to_string())
            .unwrap_or_default(),
        _ => __xlate_group_body(&__a.to_string(), &__sp),
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_str(__v: &str, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __body: String = match __sp.precision {
        Some(__p) => __v.chars().take(__p).collect(),
        None => __v.to_string(),
    };
    __xlate_pad_spec(__body, &__sp, false)
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}
impl serde::Serialize for __XlateNamespace {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.attrs.len()))?;
        for (k, v) in &self.attrs {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
    // Modelled object value (batch27): repr, Python type name,
    // attribute fields, and base type names for isinstance.
    // Attribute reads on a value recovered from a mock call
    // (kwargs["embed"].description) resolve against the fields
    // captured when the argument was recorded.
    Object(String, String, Vec<(String, __XlatePyVal)>, Vec<String>),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnOnce()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self {
            cleanups: Vec::new(),
            sub_failures: Vec::new(),
            long_message: true,
            max_diff: None,
            test_id: String::new(),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String {
        self.msg.clone()
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool {
        self.success
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v < 0.0 {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') {
                __m.to_string()
            } else {
                format!("{}.0", __m)
            };
            return format!(
                "{}e{}{:02}",
                __mant,
                if __exp < 0 { "-" } else { "+" },
                __exp.abs()
            );
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') {
        __s
    } else {
        format!("{}.0", __s)
    }
}
fn __xlate_py_str_repr(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => {
            if *__b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!(
                    "({})",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() {
                "set()".to_string()
            } else {
                format!(
                    "{{{}}}",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Dict(__pairs) => format!(
            "{{{}}}",
            __pairs
                .iter()
                .map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
        __XlatePyVal::Object(__r, _, _, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
        __XlatePyVal::Object(_, __t, _, _) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") {
                    __parts.pop();
                } else if !__abs {
                    __parts.push("..");
                }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs {
        format!("/{}", __joined)
    } else if __joined.is_empty() {
        ".".to_string()
    } else {
        __joined
    }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    // unittest.mock.ANY compares equal to everything.
    if matches!(__a, Repr(__r, _) if __r == "<ANY>")
        || matches!(__b, Repr(__r, _) if __r == "<ANY>")
    {
        return true;
    }
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter()
                        .any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        (Object(__x, _, _, _), Object(__y, _, _, _)) => __x == __y,
        (Object(__x, _, _, _), Repr(__y, _)) => __x == __y,
        (Repr(__x, _), Object(__y, _, _, _)) => __x == __y,
        _ => __xlate_py_num_cmp(__a, __b) == Some(std::cmp::Ordering::Equal),
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => {
            !__xs.is_empty()
        }
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
        __XlatePyVal::Object(_, __t, __fields, _) => {
            // discord.py flag objects are bool(value); an Embed
            // is truthy exactly when it carries any content
            // (oracle-measured, discord.py 2.7.1).
            let __field = |__n: &str| {
                __fields
                    .iter()
                    .find(|(__k, _)| __k == __n)
                    .map(|(_, __v)| __v)
            };
            match __t.as_str() {
                "Permissions" | "Intents" | "MessageFlags" => {
                    matches!(__field("value"), Some(__XlatePyVal::Int(__n)) if *__n != 0)
                }
                "Embed" => {
                    let __set = |__n: &str| matches!(__field(__n), Some(__v) if !matches!(__v, __XlatePyVal::Null));
                    let __proxy_set = |__n: &str| match __field(__n) {
                        Some(__XlatePyVal::Object(_, _, __pf, _)) => __pf
                            .iter()
                            .any(|(_, __v)| !matches!(__v, __XlatePyVal::Null)),
                        _ => false,
                    };
                    __set("title")
                        || __set("description")
                        || __set("url")
                        || __set("color")
                        || __set("timestamp")
                        || __proxy_set("footer")
                        || __proxy_set("image")
                        || __proxy_set("thumbnail")
                        || __proxy_set("author")
                        || matches!(__field("fields"), Some(__XlatePyVal::List(__xs)) if !__xs.is_empty())
                }
                _ => true,
            }
        }
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => __xlate_py_num_cmp(__a, __b),
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val)))
                .collect(),
        ),
    }
}
fn __xlate_py_items(__v: __XlatePyVal) -> Vec<__XlatePyVal> {
    // Python iteration items: dict yields keys, str yields
    // one-character strings, bytes yields ints.
    match __v {
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => __xs,
        __XlatePyVal::Dict(__pairs) => __pairs.into_iter().map(|(__k, _)| __k).collect(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        __XlatePyVal::Bytes(__b) => __b
            .into_iter()
            .map(|__x| __XlatePyVal::Int(__x as i128))
            .collect(),
        __other => vec![__other],
    }
}
fn __xlate_py_set_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __out: Vec<__XlatePyVal> = Vec::new();
    for __item in __xlate_py_items(__v) {
        if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
            __out.push(__item);
        }
    }
    __XlatePyVal::Set(__out)
}
fn __xlate_py_list_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::List(__xlate_py_items(__v))
}
fn __xlate_py_tuple_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::Tuple(__xlate_py_items(__v))
}
fn __xlate_py_dict_of(__v: __XlatePyVal) -> __XlatePyVal {
    match __v {
        __XlatePyVal::Dict(__pairs) => __XlatePyVal::Dict(__pairs),
        __other => {
            let mut __pairs: Vec<(__XlatePyVal, __XlatePyVal)> = Vec::new();
            for __item in __xlate_py_items(__other) {
                let __kv = __xlate_py_items(__item);
                if __kv.len() == 2 {
                    if let Some(__slot) = __pairs
                        .iter_mut()
                        .find(|(__k, _)| __xlate_py_eq(__k, &__kv[0]))
                    {
                        __slot.1 = __kv[1].clone();
                    } else {
                        __pairs.push((__kv[0].clone(), __kv[1].clone()));
                    }
                }
            }
            __XlatePyVal::Dict(__pairs)
        }
    }
}
fn __xlate_py_sorted_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __items = __xlate_py_items(__v);
    __items.sort_by(|__a, __b| __xlate_py_cmp(__a, __b).unwrap_or(std::cmp::Ordering::Equal));
    __XlatePyVal::List(__items)
}
fn __xlate_py_int_val(__v: &__XlatePyVal) -> Option<i128> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1 } else { 0 }),
        __XlatePyVal::Int(__n) => Some(*__n),
        _ => None,
    }
}
fn __xlate_py_is_num(__v: &__XlatePyVal) -> bool {
    matches!(
        __v,
        __XlatePyVal::Bool(_) | __XlatePyVal::Int(_) | __XlatePyVal::Float(_)
    )
}
fn __xlate_py_num_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    // Exact int/float comparison (CPython semantics): no f64
    // rounding of large ints.  None for NaN or non-numeric.
    use std::cmp::Ordering::*;
    let __ai = __xlate_py_int_val(__a);
    let __bi = __xlate_py_int_val(__b);
    match (__ai, __bi) {
        (Some(__x), Some(__y)) => return Some(__x.cmp(&__y)),
        _ => {}
    }
    let __int_float = |__i: i128, __f: f64| -> Option<std::cmp::Ordering> {
        if __f.is_nan() {
            return None;
        }
        if __f == f64::INFINITY {
            return Some(Less);
        }
        if __f == f64::NEG_INFINITY {
            return Some(Greater);
        }
        // 2^127: first f64 above every i128.
        if __f >= 170141183460469231731687303715884105728.0 {
            return Some(Less);
        }
        if __f < -170141183460469231731687303715884105728.0 {
            return Some(Greater);
        }
        let __fi = __f as i128;
        match __i.cmp(&__fi) {
            Equal => {
                if __f == __fi as f64 {
                    Some(Equal)
                } else if __f > 0.0 {
                    Some(Less)
                } else {
                    Some(Greater)
                }
            }
            __o => Some(__o),
        }
    };
    match (__a, __b) {
        (_, __XlatePyVal::Float(__f)) if __ai.is_some() => __int_float(__ai.unwrap(), *__f),
        (__XlatePyVal::Float(__f), _) if __bi.is_some() => {
            __int_float(__bi.unwrap(), *__f).map(|__o| __o.reverse())
        }
        (__XlatePyVal::Float(__x), __XlatePyVal::Float(__y)) => __x.partial_cmp(__y),
        _ => None,
    }
}
fn __xlate_py_compare(__op: &str, __a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use std::cmp::Ordering::*;
    match __op {
        "==" => __xlate_py_eq(__a, __b),
        "!=" => !__xlate_py_eq(__a, __b),
        "in" => __xlate_py_contains(__b, __a),
        "not in" => !__xlate_py_contains(__b, __a),
        "is" => __xlate_py_is(__a, __b),
        "is not" => !__xlate_py_is(__a, __b),
        "<" | "<=" | ">" | ">=" => match __xlate_py_cmp(__a, __b) {
            Some(__o) => match __op {
                "<" => __o == Less,
                "<=" => __o != Greater,
                ">" => __o == Greater,
                _ => __o != Less,
            },
            None => {
                if __xlate_py_is_num(__a) && __xlate_py_is_num(__b) {
                    // NaN comparison is False, not an error.
                    false
                } else if matches!((__a, __b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                    // Set ordering is subset comparison.
                    let (__x, __y) = match (__a, __b) {
                        (__XlatePyVal::Set(__x), __XlatePyVal::Set(__y)) => (__x, __y),
                        _ => unreachable!(),
                    };
                    let __subset = __x
                        .iter()
                        .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    let __superset = __y
                        .iter()
                        .all(|__u| __x.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    match __op {
                        "<=" => __subset,
                        "<" => __subset && !__superset,
                        ">=" => __superset,
                        _ => __superset && !__subset,
                    }
                } else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' not supported between instances of '{}' and '{}'",
                            __op,
                            __xlate_py_type_name(__a),
                            __xlate_py_type_name(__b)
                        ),
                    )
                }
            }
        },
        _ => false,
    }
}
fn __xlate_py_is(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    // Identity is only modelled for the singletons; the
    // converter emits this only when one side is a singleton
    // literal, where identity and the checks below coincide.
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        _ => false,
    }
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_matching_blocks(__a: &[char], __b: &[char]) -> Vec<(usize, usize, usize)> {
    // difflib.SequenceMatcher matching blocks (gestalt), with
    // the autojunk heuristic for long sequences.
    use std::collections::{HashMap, HashSet};
    let mut __b2j: HashMap<char, Vec<usize>> = HashMap::new();
    for (__j, __c) in __b.iter().enumerate() {
        __b2j.entry(*__c).or_default().push(__j);
    }
    if __b.len() >= 200 {
        let __test = __b.len() / 100 + 1;
        __b2j.retain(|_, __idx| __idx.len() <= __test);
    }
    fn longest(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
    ) -> (usize, usize, usize) {
        let (mut __besti, mut __bestj, mut __bestsize) = (__alo, __blo, 0usize);
        let mut __j2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for __i in __alo..__ahi {
            let mut __newj2len: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            if let Some(__js) = __b2j.get(&__a[__i]) {
                for &__j in __js {
                    if __j < __blo {
                        continue;
                    }
                    if __j >= __bhi {
                        break;
                    }
                    let __k = __j2len.get(&__j.wrapping_sub(1)).copied().unwrap_or(0) + 1;
                    __newj2len.insert(__j, __k);
                    if __k > __bestsize {
                        __besti = __i + 1 - __k;
                        __bestj = __j + 1 - __k;
                        __bestsize = __k;
                    }
                }
            }
            __j2len = __newj2len;
        }
        // Extend over junk-free equal elements (no junk set:
        // autojunk only removes popular elements from b2j, and
        // difflib still extends matches over them).
        while __besti > __alo && __bestj > __blo && __a[__besti - 1] == __b[__bestj - 1] {
            __besti -= 1;
            __bestj -= 1;
            __bestsize += 1;
        }
        while __besti + __bestsize < __ahi
            && __bestj + __bestsize < __bhi
            && __a[__besti + __bestsize] == __b[__bestj + __bestsize]
        {
            __bestsize += 1;
        }
        let _ = __b;
        (__besti, __bestj, __bestsize)
    }
    fn collect(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
        __out: &mut Vec<(usize, usize, usize)>,
    ) {
        let (__i, __j, __k) = longest(__a, __b, __b2j, __alo, __ahi, __blo, __bhi);
        if __k == 0 {
            return;
        }
        if __alo < __i && __blo < __j {
            collect(__a, __b, __b2j, __alo, __i, __blo, __j, __out);
        }
        __out.push((__i, __j, __k));
        if __i + __k < __ahi && __j + __k < __bhi {
            collect(__a, __b, __b2j, __i + __k, __ahi, __j + __k, __bhi, __out);
        }
    }
    let mut __blocks = Vec::new();
    collect(__a, __b, &__b2j, 0, __a.len(), 0, __b.len(), &mut __blocks);
    // Merge adjacent blocks.
    let mut __merged: Vec<(usize, usize, usize)> = Vec::new();
    for __blk in __blocks {
        if let Some(__last) = __merged.last_mut() {
            if __last.0 + __last.2 == __blk.0 && __last.1 + __last.2 == __blk.1 {
                __last.2 += __blk.2;
                continue;
            }
        }
        __merged.push(__blk);
    }
    let _: HashSet<char> = HashSet::new();
    __merged
}
fn __xlate_ndiff_pair(__a: &str, __b: &str) -> String {
    // difflib.ndiff([a], [b]) joined: caret marker lines only
    // when the SequenceMatcher ratio reaches 0.75 (batch23:
    // [1, True, 2.0] vs [1, 2] has no caret lines in CPython).
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let __blocks = __xlate_matching_blocks(&__ac, &__bc);
    let __matches: usize = __blocks.iter().map(|__blk| __blk.2).sum();
    let __ratio = if __ac.len() + __bc.len() == 0 {
        1.0
    } else {
        2.0 * __matches as f64 / (__ac.len() + __bc.len()) as f64
    };
    if __ratio < 0.75 {
        return format!("- {}\n+ {}", __a, __b);
    }
    let mut __ma = vec![' '; __ac.len()];
    let mut __mb = vec![' '; __bc.len()];
    let (mut __ai, mut __bi) = (0usize, 0usize);
    let mut __mark = |__ai: usize,
                      __aj: usize,
                      __bi: usize,
                      __bj: usize,
                      __ma: &mut Vec<char>,
                      __mb: &mut Vec<char>| {
        if __ai < __aj && __bi < __bj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '^';
            }
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '^';
            }
        } else if __ai < __aj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '-';
            }
        } else if __bi < __bj {
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '+';
            }
        }
    };
    for &(__i, __j, __k) in &__blocks {
        __mark(__ai, __i, __bi, __j, &mut __ma, &mut __mb);
        __ai = __i + __k;
        __bi = __j + __k;
    }
    __mark(__ai, __ac.len(), __bi, __bc.len(), &mut __ma, &mut __mb);
    let __trim = |__m: &[char]| -> String {
        let __s: String = __m.iter().collect();
        __s.trim_end().to_string()
    };
    let __sa = __trim(&__ma);
    let __sb = __trim(&__mb);
    let mut __out = format!("- {}", __a);
    if !__sa.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sa));
    }
    __out.push_str(&format!("\n+ {}", __b));
    if !__sb.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sb));
    }
    __out
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) {
                "Lists"
            } else {
                "Tuples"
            };
            let __singular = if matches!(__a, List(_)) {
                "list"
            } else {
                "tuple"
            };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n{}", __xlate_ndiff_pair(&__ra, &__rb)));
            __out
        }
        (Dict(_), Dict(_)) => {
            format!("{} != {}\n{}", __ra, __rb, __xlate_ndiff_pair(&__ra, &__rb))
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let __only_b: Vec<String> = __y
                .iter()
                .filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!(
                    "Items in the first set but not the second:\n{}",
                    __only_a.join("\n")
                ));
            }
            if !__only_b.is_empty() {
                __parts.push(format!(
                    "Items in the second set but not the first:\n{}",
                    __only_b.join("\n")
                ));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(
            __long,
            format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
            __msg,
        );
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not true", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not false", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "'in <string>' requires string as left operand, not {}",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() {
                    true
                } else {
                    __b.windows(__m.len()).any(|__w| __w == __m.as_slice())
                }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "a bytes-like object is required, not '{}'",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "argument of type '{}' is not iterable",
                __xlate_py_type_name(__container)
            ),
        ),
    }
}
fn __xlate_assert_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} not found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_not_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} unexpectedly found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_cmp(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __op: &str,
    __long: bool,
    __msg: Option<String>,
) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            if __xlate_py_is_num(&__a) && __xlate_py_is_num(&__b) {
                // NaN: every ordering comparison is False, so
                // the assertion fails (CPython unittest checks
                // `if not first > second`).
                let __phrase = match __op {
                    "greater" => "not greater than",
                    "greater_equal" => "not greater than or equal to",
                    "less" => "not less than",
                    _ => "not less than or equal to",
                };
                __xlate_assert_fail(
                    __long,
                    format!(
                        "{} {} {}",
                        __xlate_py_repr(&__a),
                        __phrase,
                        __xlate_py_repr(&__b)
                    ),
                    __msg,
                );
            }
            if matches!((&__a, &__b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                // Set ordering is subset comparison; neither
                // subset nor superset may hold.
                let __ok = __xlate_py_compare(
                    match __op {
                        "greater" => ">",
                        "greater_equal" => ">=",
                        "less" => "<",
                        _ => "<=",
                    },
                    &__a,
                    &__b,
                );
                if !__ok {
                    let __phrase = match __op {
                        "greater" => "not greater than",
                        "greater_equal" => "not greater than or equal to",
                        "less" => "not less than",
                        _ => "not less than or equal to",
                    };
                    __xlate_assert_fail(
                        __long,
                        format!(
                            "{} {} {}",
                            __xlate_py_repr(&__a),
                            __phrase,
                            __xlate_py_repr(&__b)
                        ),
                        __msg,
                    );
                }
                return;
            }
            let __sym = match __op {
                "greater" => ">",
                "greater_equal" => ">=",
                "less" => "<",
                _ => "<=",
            };
            __xlate_raise(
                "TypeError",
                format!(
                    "'{}' not supported between instances of '{}' and '{}'",
                    __sym,
                    __xlate_py_type_name(&__a),
                    __xlate_py_type_name(&__b)
                ),
            );
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(
            __long,
            format!(
                "{} {} {}",
                __xlate_py_repr(&__a),
                __phrase,
                __xlate_py_repr(&__b)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_is_instance(
    __v: __XlatePyVal,
    __types: &[&str],
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __actual = __xlate_py_type_name(&__v);
    let __bases: Vec<String> = match &__v {
        __XlatePyVal::Object(_, _, _, __b) => __b.clone(),
        _ => Vec::new(),
    };
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" {
            return true;
        }
        if __expected == __actual {
            return true;
        }
        if __bases.iter().any(|__b| __b == __expected) {
            return true;
        }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!(
            "({})",
            __types
                .iter()
                .map(|__t| format!("<class '{}'>", __t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if __is == __negate {
        let __standard = if __negate {
            format!(
                "{} is an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        } else {
            format!(
                "{} is not an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __places: Option<i64>,
    __delta: Option<f64>,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise(
            "TypeError",
            "assertAlmostEqual requires numeric arguments".to_string(),
        ),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate {
            __diff > __d
        } else {
            __diff <= __d
        };
        if !__ok {
            let __standard = if __negate {
                format!(
                    "{} == {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            } else {
                format!(
                    "{} != {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate {
        __rounded != 0.0
    } else {
        __rounded == 0.0
    };
    if !__ok {
        let __standard = if __negate {
            format!(
                "{} == {} within {} places",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places
            )
        } else {
            format!(
                "{} != {} within {} places ({} difference)",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places,
                __xlate_py_float_repr(__diff)
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(
    __text: String,
    __pattern: String,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex matched: {} matches {} in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(__m.as_str()),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex didn't match: {} not found in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e
            .kind
            .split('|')
            .next()
            .unwrap_or("Exception")
            .to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_catch_future<F: std::future::Future<Output = ()>>(
    __f: F,
) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    })
    .await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!(
            "Traceback (most recent call last):\n{}: {}\n",
            __kind, __msg
        )
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast
            && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(
        &mut self,
        __display: &str,
        __id: &str,
        __outcome: &str,
        __body: &str,
        __skip_reason: &str,
        __sub_failures: &[(String, String, String)],
        __extra: &[(String, String, String)],
    ) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures
                .push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
            match __outcome {
                "ok" => {
                    if __sub_failed {
                        for _ in __sub_failures {
                            self.dot('F');
                        }
                        if self.verbosity > 1 {
                            eprintln!();
                            for (__label, _, _) in __sub_failures {
                                if __label.is_empty() {
                                    eprintln!("  {} ... FAIL", __display);
                                } else {
                                    eprintln!("  {} ({}) ... FAIL", __display, __label);
                                }
                            }
                        }
                    } else {
                        self.dot('.');
                        self.verbose_word("ok");
                    }
                }
                "fail" => {
                    self.dot('F');
                    self.verbose_word("FAIL");
                    self.failures
                        .push((__display.to_string(), __body.to_string()));
                }
                "error" => {
                    self.dot('E');
                    self.verbose_word("ERROR");
                    self.errors
                        .push((__display.to_string(), __body.to_string()));
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    if self.verbosity > 1 {
                        eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                    }
                }
                "xfail" => {
                    self.dot('x');
                    self.expected_failures += 1;
                    self.verbose_word("expected failure");
                }
                "xpass" => {
                    self.dot('u');
                    self.verbose_word("unexpected success");
                    self.unexpected.push(__display.to_string());
                }
                _ => {}
            }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors
            .push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!(
                "AttributeError: module '{}' has no attribute '{}'\n",
                __module, __name
            ),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0
            && self.skipped == 0
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(
    __argv: Option<Vec<String>>,
    __verbosity: Option<i64>,
    __failfast: Option<bool>,
    __buffer: Option<bool>,
) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw
        .first()
        .cloned()
        .unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full
        .rsplit('/')
        .next()
        .unwrap_or(&__prog_full)
        .to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(
    __opts: &__XlateTestOpts,
    __module: &str,
    __class: &str,
    __method: &str,
) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts
            .patterns
            .iter()
            .any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(
    __opts: &__XlateTestOpts,
    __name: &str,
    __module: &str,
    __classes: &[(&str, &[&str])],
) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning {
        message: __message,
        category: __category.to_string(),
    };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(
    __res: Result<(), (String, String)>,
    __match: &str,
    __display: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc {
                kind: __kind.clone(),
                msg: __text.clone(),
            };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __text),
                        __msg,
                    );
                }
            }
            __XlateExcContext {
                exception: __XlateRaisedExc {
                    kind: __kind,
                    msg: __text,
                },
            }
        }
    }
}
fn __xlate_check_logs(
    __res: Result<(), (String, String)>,
    __records: Vec<(i64, String, String)>,
    __target_name: String,
    __level: i64,
    __no_logs: bool,
    __long: bool,
) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records
        .iter()
        .map(|(__lvl, __name, __msg)| {
            format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)
        })
        .collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(
                __long,
                format!(
                    "Unexpected logs found: [{}]",
                    __output
                        .iter()
                        .map(|__s| __xlate_py_str_repr(__s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            );
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(
            __long,
            format!(
                "no logs of level {} or higher triggered on {}",
                __xlate_log_level_name(__level),
                __target_name
            ),
            None,
        );
    }
    __XlateLogsContext {
        output: __output,
        records: __records
            .into_iter()
            .map(|(__lvl, __name, __msg)| __XlateLogRecord {
                levelno: __lvl,
                levelname: __xlate_log_level_name(__lvl),
                name: __name,
                msg: __msg,
            })
            .collect(),
    }
}
fn __xlate_check_warns(
    __res: Result<(), (String, String)>,
    __warnings: Vec<__XlateWarning>,
    __expected: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings
        .iter()
        .find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __w.message),
                        __msg,
                    );
                }
            }
            __XlateWarnContext {
                warning: __w.clone(),
                filename: String::new(),
                lineno: 0,
            }
        }
    }
}

fn __xlate_assert_count_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!(
                "First has {}, Second has {}:  {}",
                __c1,
                __c2,
                __xlate_py_repr(__d)
            ));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(
            __long,
            format!("Element counts were not equal:\n{}", __lines.join("\n")),
            __msg,
        );
    }
}
// ---- unittest.mock runtime (batch25) ----
// A mock is a shared handle (Rc<RefCell<..>>): clones alias the
// same object, as Python references do.  Child attributes are
// created once and cached (mock.foo is mock.foo), calls and
// awaits are recorded separately (AsyncMock records the call at
// call time and the await when the returned coroutine is
// awaited), and assertion messages mirror CPython 3.12
// unittest.mock wording.
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateCall {
    args: Vec<__XlatePyVal>,
    kwargs: Vec<(String, __XlatePyVal)>,
    is_none: bool,
}
impl __XlateCall {
    fn new(args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> Self {
        Self {
            args,
            kwargs,
            is_none: false,
        }
    }
    fn none() -> Self {
        Self {
            args: Vec::new(),
            kwargs: Vec::new(),
            is_none: true,
        }
    }
    fn repr_named(&self, __name: &str) -> String {
        let mut __parts: Vec<String> = self.args.iter().map(__xlate_py_repr).collect();
        for (__k, __v) in &self.kwargs {
            __parts.push(format!("{}={}", __k, __xlate_py_repr(__v)));
        }
        format!("{}({})", __name, __parts.join(", "))
    }
    fn repr(&self) -> String {
        self.repr_named("call")
    }
    fn matches(&self, __other: &__XlateCall) -> bool {
        !self.is_none
            && !__other.is_none
            && self.args.len() == __other.args.len()
            && self
                .args
                .iter()
                .zip(__other.args.iter())
                .all(|(__a, __b)| __xlate_py_eq(__a, __b))
            && self.kwargs.len() == __other.kwargs.len()
            && self.kwargs.iter().all(|(__k, __v)| {
                __other
                    .kwargs
                    .iter()
                    .any(|(__k2, __v2)| __k == __k2 && __xlate_py_eq(__v, __v2))
            })
    }
    fn args_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'args'".to_string(),
            );
        }
        __XlatePyVal::Tuple(self.args.clone())
    }
    fn kwargs_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'kwargs'".to_string(),
            );
        }
        __XlatePyVal::Dict(
            self.kwargs
                .iter()
                .map(|(__k, __v)| (__XlatePyVal::Str(__k.clone()), __v.clone()))
                .collect(),
        )
    }
    fn pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __XlatePyVal::Null
        } else {
            __XlatePyVal::Repr(self.repr(), "_Call".to_string())
        }
    }
}
impl std::fmt::Display for __XlateCall {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_none {
            write!(__f, "None")
        } else {
            write!(__f, "{}", self.repr())
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockRet {
    Py(__XlatePyVal),
    Mock(__XlateMock),
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSideItem {
    Py(__XlatePyVal),
    Mock(__XlateMock),
    Exc(String, String),
    Default,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSide {
    Exc(String, String),
    List(Vec<__XlateMockSideItem>),
}
#[allow(dead_code)]
struct __XlateMockInner {
    kind: String,
    name: String,
    mock_name: String,
    parent: Option<__XlateMock>,
    attrs: std::collections::HashMap<String, __XlateMock>,
    values: std::collections::HashMap<String, __XlatePyVal>,
    return_val: Option<__XlateMockRet>,
    side: Option<__XlateMockSide>,
    calls: Vec<__XlateCall>,
    awaits: Vec<__XlateCall>,
    mock_calls: Vec<String>,
    payload: Option<__XlatePyVal>,
    pending: Option<(__XlateMock, __XlateCall)>,
    awaited_done: bool,
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMock {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockInner>>,
}
impl std::fmt::Debug for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
impl std::fmt::Display for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__v) => write!(__f, "{}", __xlate_py_str(&__v)),
            None => write!(__f, "{}", self.py_repr()),
        }
    }
}
impl serde::Serialize for __XlateMock {
    fn serialize<S: serde::Serializer>(&self, __s: S) -> Result<S::Ok, S::Error> {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__XlatePyVal::Null) => __s.serialize_none(),
            Some(__XlatePyVal::Bool(__b)) => __s.serialize_bool(__b),
            Some(__XlatePyVal::Int(__i)) => __s.serialize_i64(__i as i64),
            Some(__XlatePyVal::Float(__f)) => __s.serialize_f64(__f),
            Some(__XlatePyVal::Str(__st)) => __s.serialize_str(&__st),
            _ => __s.serialize_str(&self.py_repr()),
        }
    }
}
impl __XlateMock {
    fn new_named(kind: &str, name: &str) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockInner {
                kind: kind.to_string(),
                name: name.to_string(),
                mock_name: name.rsplit('.').next().unwrap_or(name).to_string(),
                parent: None,
                attrs: std::collections::HashMap::new(),
                values: std::collections::HashMap::new(),
                return_val: None,
                side: None,
                calls: Vec::new(),
                awaits: Vec::new(),
                mock_calls: Vec::new(),
                payload: None,
                pending: None,
                awaited_done: false,
            })),
        }
    }
    fn new(kind: &str) -> Self {
        Self::new_named(kind, "mock")
    }
    fn from_pyval(__v: __XlatePyVal) -> Self {
        let __m = Self::new_named("MagicMock", "mock");
        __m.inner.borrow_mut().payload = Some(__v);
        __m
    }
    fn pyval(&self) -> __XlatePyVal {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __v.clone(),
            None => __XlatePyVal::Repr(self.py_repr_inner(&__inner), __inner.kind.clone()),
        }
    }
    fn py_repr_inner(&self, __inner: &__XlateMockInner) -> String {
        if let Some(__v) = &__inner.payload {
            return __xlate_py_repr(__v);
        }
        let __id = std::rc::Rc::as_ptr(&self.inner) as usize;
        if __inner.name == "mock" {
            format!("<{} id='{}'>", __inner.kind, __id)
        } else {
            format!("<{} name='{}' id='{}'>", __inner.kind, __inner.name, __id)
        }
    }
    fn py_repr(&self) -> String {
        let __inner = self.inner.borrow();
        self.py_repr_inner(&__inner)
    }
    fn truthy(&self) -> bool {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __xlate_py_truthy(__v),
            None => true,
        }
    }
    fn is_payload_null(&self) -> bool {
        matches!(self.inner.borrow().payload, Some(__XlatePyVal::Null))
    }
    fn child_kind(kind: &str) -> &str {
        match kind {
            "AsyncMock" => "AsyncMock",
            "MagicMock" => "MagicMock",
            _ => "Mock",
        }
    }
    fn attr(&self, __attr: &str) -> __XlateMock {
        {
            let __inner = self.inner.borrow();
            if let Some(__v) = __inner.values.get(__attr) {
                return Self::from_pyval(__v.clone());
            }
            if let Some(__m) = __inner.attrs.get(__attr) {
                return __m.clone();
            }
        }
        let (kind, name) = {
            let __inner = self.inner.borrow();
            (
                Self::child_kind(&__inner.kind).to_string(),
                format!("{}.{}", __inner.name, __attr),
            )
        };
        let __child = Self::new_named(&kind, &name);
        __child.inner.borrow_mut().mock_name = __attr.to_string();
        __child.inner.borrow_mut().parent = Some(self.clone());
        self.inner
            .borrow_mut()
            .attrs
            .insert(__attr.to_string(), __child.clone());
        __child
    }
    fn set_attr_mock(&self, __attr: &str, __v: __XlateMock) {
        let mut __inner = self.inner.borrow_mut();
        __inner.values.remove(__attr);
        __inner.attrs.insert(__attr.to_string(), __v);
    }
    fn set_attr_py(&self, __attr: &str, __v: __XlatePyVal) {
        let mut __inner = self.inner.borrow_mut();
        __inner.attrs.remove(__attr);
        __inner.values.insert(__attr.to_string(), __v);
    }
    fn return_value(&self) -> __XlateMock {
        let __ret = self.inner.borrow().return_val.clone();
        match __ret {
            Some(__XlateMockRet::Py(__v)) => Self::from_pyval(__v),
            Some(__XlateMockRet::Mock(__m)) => __m,
            None => {
                if let Some(__m) = self.inner.borrow().attrs.get("return_value") {
                    return __m.clone();
                }
                let (kind, name) = {
                    let __inner = self.inner.borrow();
                    (
                        Self::child_kind(&__inner.kind).to_string(),
                        format!("{}()", __inner.name),
                    )
                };
                let __child = Self::new_named(&kind, &name);
                __child.inner.borrow_mut().parent = Some(self.clone());
                self.inner
                    .borrow_mut()
                    .attrs
                    .insert("return_value".to_string(), __child.clone());
                __child
            }
        }
    }
    fn set_return_py(&self, __v: __XlatePyVal) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Py(__v));
    }
    fn set_return_mock(&self, __m: __XlateMock) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Mock(__m));
    }
    fn set_side_exc(&self, kind: &str, msg: String) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::Exc(kind.to_string(), msg));
    }
    fn set_side_list(&self, items: Vec<__XlateMockSideItem>) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::List(items));
    }
    fn clear_side(&self) {
        self.inner.borrow_mut().side = None;
    }
    fn side_is_none(&self) -> bool {
        self.inner.borrow().side.is_none()
    }
    fn record_mock_call(&self, __call: &__XlateCall) {
        // Ancestors see this call in mock_calls as call.<path>(...)
        let mut __cur = self.clone();
        loop {
            let __parent = __cur.inner.borrow().parent.clone();
            match __parent {
                Some(__p) => {
                    let __path = {
                        let __self_name = self.inner.borrow().name.clone();
                        let __parent_name = __p.inner.borrow().name.clone();
                        __self_name
                            .strip_prefix(&__parent_name)
                            .map(|__s| __s.trim_start_matches('.').to_string())
                            .unwrap_or_default()
                    };
                    let __entry = if __path.is_empty() {
                        __call.repr()
                    } else {
                        __call.repr_named(&format!("call.{}", __path))
                    };
                    __p.inner.borrow_mut().mock_calls.push(__entry);
                    __cur = __p;
                }
                None => break,
            }
        }
    }
    fn apply(&self) -> __XlateMock {
        let __side = self.inner.borrow().side.clone();
        match __side {
            Some(__XlateMockSide::Exc(kind, msg)) => __xlate_raise(&kind, msg),
            Some(__XlateMockSide::List(items)) => {
                if items.is_empty() {
                    let kind = self.inner.borrow().kind.clone();
                    if kind == "AsyncMock" {
                        __xlate_raise("StopAsyncIteration", String::new());
                    } else {
                        __xlate_raise("StopIteration", String::new());
                    }
                }
                let mut __items = items;
                let __first = __items.remove(0);
                self.inner.borrow_mut().side = Some(__XlateMockSide::List(__items));
                match __first {
                    __XlateMockSideItem::Py(__v) => Self::from_pyval(__v),
                    __XlateMockSideItem::Mock(__m) => __m,
                    __XlateMockSideItem::Exc(kind, msg) => __xlate_raise(&kind, msg),
                    __XlateMockSideItem::Default => self.return_value(),
                }
            }
            None => self.return_value(),
        }
    }
    fn call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> __XlateMock {
        let __call = __XlateCall::new(args, kwargs);
        self.inner.borrow_mut().calls.push(__call.clone());
        self.record_mock_call(&__call);
        let kind = self.inner.borrow().kind.clone();
        if kind == "AsyncMock" {
            let __pending =
                Self::new_named("AsyncMock", &format!("{}()", self.inner.borrow().name));
            __pending.inner.borrow_mut().pending = Some((self.clone(), __call));
            __pending
        } else {
            self.apply()
        }
    }
    fn call_count(&self) -> i64 {
        self.inner.borrow().calls.len() as i64
    }
    fn await_count(&self) -> i64 {
        self.inner.borrow().awaits.len() as i64
    }
    fn called(&self) -> bool {
        !self.inner.borrow().calls.is_empty()
    }
    fn call_args(&self) -> __XlateCall {
        self.inner
            .borrow()
            .calls
            .last()
            .cloned()
            .unwrap_or_else(__XlateCall::none)
    }
    fn await_args(&self) -> __XlateCall {
        self.inner
            .borrow()
            .awaits
            .last()
            .cloned()
            .unwrap_or_else(__XlateCall::none)
    }
    fn call_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().calls.clone()
    }
    fn await_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().awaits.clone()
    }
    fn reset_mock(&self) {
        {
            let mut __inner = self.inner.borrow_mut();
            __inner.calls.clear();
            __inner.awaits.clear();
            __inner.mock_calls.clear();
        }
        let __children: Vec<__XlateMock> = self.inner.borrow().attrs.values().cloned().collect();
        for __c in __children {
            __c.reset_mock();
        }
    }
    fn mock_name(&self) -> String {
        self.inner.borrow().mock_name.clone()
    }
    fn fail(&self, msg: String) -> ! {
        __xlate_raise("AssertionError", msg)
    }
    fn assert_called(&self) {
        if self.inner.borrow().calls.is_empty() {
            self.fail(format!(
                "Expected '{}' to have been called.",
                self.mock_name()
            ));
        }
    }
    fn assert_called_once(&self) {
        let __n = self.call_count();
        if __n != 1 {
            let mut __msg = format!(
                "Expected '{}' to have been called once. Called {} times.",
                self.mock_name(),
                __n
            );
            let __mc = self.inner.borrow().mock_calls.clone();
            if !__mc.is_empty() {
                __msg.push_str(&format!("\nCalls: [{}].", __mc.join(", ")));
            }
            self.fail(__msg);
        }
    }
    fn assert_not_called(&self) {
        let __calls = self.inner.borrow().calls.clone();
        if !__calls.is_empty() {
            self.fail(format!(
                "Expected '{}' to not have been called. Called {} times.\nCalls: [{}].",
                self.mock_name(),
                __calls.len(),
                __calls
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    fn assert_called_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.call_args();
        if __actual.is_none || !__expected.matches(&__actual) {
            self.fail(format!(
                "expected call not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                if __actual.is_none {
                    "not called.".to_string()
                } else {
                    __actual.repr_named(&self.mock_name())
                }
            ));
        }
    }
    fn assert_called_once_with(
        &self,
        args: Vec<__XlatePyVal>,
        kwargs: Vec<(String, __XlatePyVal)>,
    ) {
        let __n = self.call_count();
        if __n != 1 {
            self.fail(format!(
                "Expected '{}' to be called once. Called {} times.",
                self.mock_name(),
                __n
            ));
        }
        self.assert_called_with(args, kwargs);
    }
    fn assert_any_call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self
            .inner
            .borrow()
            .calls
            .iter()
            .any(|__c| __expected.matches(__c))
        {
            self.fail(format!(
                "{} call not found",
                __expected.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_awaited(&self) {
        if self.inner.borrow().awaits.is_empty() {
            self.fail(format!(
                "Expected {} to have been awaited.",
                self.mock_name()
            ));
        }
    }
    fn assert_awaited_once(&self) {
        let __n = self.await_count();
        if __n != 1 {
            self.fail(format!(
                "Expected {} to have been awaited once. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_not_awaited(&self) {
        let __n = self.await_count();
        if __n != 0 {
            self.fail(format!(
                "Expected {} to not have been awaited. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_awaited_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.await_args();
        if __actual.is_none {
            self.fail(format!(
                "Expected await: {}\nNot awaited",
                __expected.repr_named(&self.mock_name())
            ));
        }
        if !__expected.matches(&__actual) {
            self.fail(format!(
                "expected await not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                __actual.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_awaited_once_with(
        &self,
        args: Vec<__XlatePyVal>,
        kwargs: Vec<(String, __XlatePyVal)>,
    ) {
        self.assert_awaited_once();
        self.assert_awaited_with(args, kwargs);
    }
    fn assert_any_await(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self
            .inner
            .borrow()
            .awaits
            .iter()
            .any(|__c| __expected.matches(__c))
        {
            self.fail(format!(
                "{} await not found",
                __expected.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_has_calls(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().calls.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected
                    .iter()
                    .all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            __expected.len() <= __actual.len()
                && __actual.windows(__expected.len().max(1)).any(|__w| {
                    __expected
                        .iter()
                        .zip(__w.iter())
                        .all(|(__e, __a)| __e.matches(__a))
                })
                && (__expected.is_empty() || __actual.len() >= __expected.len())
        };
        if !__ok {
            self.fail(format!(
                "Calls not found.\nExpected: [{}]",
                __expected
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    fn assert_has_awaits(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().awaits.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected
                    .iter()
                    .all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            !__expected.is_empty()
                && __actual.windows(__expected.len()).any(|__w| {
                    __expected
                        .iter()
                        .zip(__w.iter())
                        .all(|(__e, __a)| __e.matches(__a))
                })
        };
        if !__ok {
            self.fail(format!(
                "Awaits not found.\nExpected: [{}]",
                __expected
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
}
impl std::future::Future for __XlateMock {
    type Output = __XlateMock;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        __cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let _ = __cx;
        let __pending = self.inner.borrow_mut().pending.take();
        match __pending {
            Some((__source, __call)) => {
                self.inner.borrow_mut().awaited_done = true;
                __source.inner.borrow_mut().awaits.push(__call);
                std::task::Poll::Ready(__source.apply())
            }
            None => {
                if self.inner.borrow().awaited_done {
                    __xlate_raise(
                        "RuntimeError",
                        "cannot reuse already awaited coroutine".to_string(),
                    );
                }
                let kind = self.inner.borrow().kind.clone();
                __xlate_raise(
                    "TypeError",
                    format!("object {} can't be used in 'await' expression", kind),
                );
            }
        }
    }
}
// patch.object / patch.dict patchers over modelled targets: a
// mock attribute, or os.environ.  start() installs and returns
// the replacement (the environ mapping for patch.dict is
// represented by its snapshot value), stop() restores exactly
// what was there before, in LIFO order via addCleanup.
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMockPatcher {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockPatcherInner>>,
}
#[allow(dead_code)]
struct __XlateMockPatcherInner {
    target: Option<__XlateMock>,
    attr: String,
    replacement: Option<__XlateMock>,
    replacement_py: Option<__XlatePyVal>,
    env_values: Option<Vec<(String, String)>>,
    env_clear: bool,
    saved_env: Option<Vec<(String, String)>>,
    saved_mock: Option<Option<__XlateMock>>,
    saved_py: Option<Option<__XlatePyVal>>,
    active: bool,
}
impl std::fmt::Debug for __XlateMockPatcher {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<unittest.mock._patch object>")
    }
}
impl __XlateMockPatcher {
    fn for_mock_attr(target: __XlateMock, attr: &str, replacement: __XlateMock) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: Some(replacement),
                replacement_py: None,
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_mock_attr_py(target: __XlateMock, attr: &str, replacement: __XlatePyVal) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: None,
                replacement_py: Some(replacement),
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_env(values: Vec<(String, String)>, clear: bool) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: None,
                attr: String::new(),
                replacement: None,
                replacement_py: None,
                env_values: Some(values),
                env_clear: clear,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn start(&self) -> __XlateMock {
        let mut __inner = self.inner.borrow_mut();
        if __inner.active {
            __xlate_raise("RuntimeError", "Patch is already started".to_string());
        }
        __inner.active = true;
        if let Some(__values) = __inner.env_values.clone() {
            let __saved: Vec<(String, String)> = std::env::vars().collect();
            if __inner.env_clear {
                for (__k, _) in &__saved {
                    std::env::remove_var(__k);
                }
            }
            for (__k, __v) in &__values {
                std::env::set_var(__k, __v);
            }
            __inner.saved_env = Some(__saved);
            let __now: Vec<(String, String)> = std::env::vars().collect();
            return __XlateMock::from_pyval(__XlatePyVal::Dict(
                __now
                    .into_iter()
                    .map(|(__k, __v)| (__XlatePyVal::Str(__k), __XlatePyVal::Str(__v)))
                    .collect(),
            ));
        }
        let __target = __inner.target.clone().unwrap();
        {
            let __t = __target.inner.borrow();
            __inner.saved_mock = Some(__t.attrs.get(&__inner.attr).cloned());
            __inner.saved_py = Some(__t.values.get(&__inner.attr).cloned());
        }
        let __attr = __inner.attr.clone();
        if let Some(__repl) = __inner.replacement.clone() {
            drop(__inner);
            __target.set_attr_mock(&__attr, __repl.clone());
            return __repl;
        }
        let __repl_py = __inner.replacement_py.clone().unwrap_or(__XlatePyVal::Null);
        drop(__inner);
        __target.set_attr_py(&__attr, __repl_py.clone());
        __XlateMock::from_pyval(__repl_py)
    }
    fn stop(&self) {
        let mut __inner = self.inner.borrow_mut();
        if !__inner.active {
            return;
        }
        __inner.active = false;
        if __inner.env_values.is_some() {
            if let Some(__saved) = __inner.saved_env.take() {
                let __current: Vec<String> = std::env::vars().map(|(__k, _)| __k).collect();
                for __k in &__current {
                    std::env::remove_var(__k);
                }
                for (__k, __v) in &__saved {
                    std::env::set_var(__k, __v);
                }
            }
            return;
        }
        let __target = __inner.target.clone().unwrap();
        let __attr = __inner.attr.clone();
        let __saved_mock = __inner.saved_mock.take().unwrap_or(None);
        let __saved_py = __inner.saved_py.take().unwrap_or(None);
        drop(__inner);
        {
            let mut __t = __target.inner.borrow_mut();
            match __saved_mock {
                Some(__m) => {
                    __t.attrs.insert(__attr.clone(), __m);
                }
                None => {
                    __t.attrs.remove(&__attr);
                }
            }
            match __saved_py {
                Some(__v) => {
                    __t.values.insert(__attr.clone(), __v);
                }
                None => {
                    __t.values.remove(&__attr);
                }
            }
        }
    }
}
#[allow(dead_code)]
struct __XlatePatchGuard {
    patcher: __XlateMockPatcher,
}
impl Drop for __XlatePatchGuard {
    fn drop(&mut self) {
        self.patcher.stop();
    }
}

fn __xlate_py_op_type_error(__op: &str, __a: &__XlatePyVal, __b: &__XlatePyVal) -> ! {
    __xlate_raise(
        "TypeError",
        format!(
            "unsupported operand type(s) for {}: '{}' and '{}'",
            __op,
            __xlate_py_type_name(__a),
            __xlate_py_type_name(__b)
        ),
    )
}
fn __xlate_py_floor_divmod_i128(__a: i128, __b: i128) -> (i128, i128) {
    // Python floor division/modulo (sign of the divisor).
    let __q = __a / __b;
    let __r = __a % __b;
    if __r != 0 && ((__r < 0) != (__b < 0)) {
        (__q - 1, __r + __b)
    } else {
        (__q, __r)
    }
}
fn __xlate_py_float_mod(__a: f64, __b: f64) -> f64 {
    // CPython float_rem: sign of the divisor.
    let mut __r = __a % __b;
    if __r != 0.0 && ((__r < 0.0) != (__b < 0.0)) {
        __r += __b;
    }
    if __r == 0.0 {
        __r = 0.0f64.copysign(__b);
    }
    __r
}
fn __xlate_py_float_floordiv(__a: f64, __b: f64) -> f64 {
    // CPython float_floor_div.
    let __m = __xlate_py_float_mod(__a, __b);
    let __div = (__a - __m) / __b;
    let mut __q = __div.floor();
    if __div - __q > 0.5 {
        __q += 1.0;
    }
    if __q == 0.0 {
        __q = 0.0f64.copysign(__a / __b);
    }
    __q
}
fn __xlate_py_repeat<T: Clone>(__xs: &[T], __n: i128) -> Vec<T> {
    if __n <= 0 || __xs.is_empty() {
        return Vec::new();
    }
    let __total = (__xs.len() as i128).checked_mul(__n);
    match __total {
        Some(__t) if __t <= 100_000_000 => {
            let mut __out = Vec::with_capacity(__t as usize);
            for _ in 0..__n {
                __out.extend_from_slice(__xs);
            }
            __out
        }
        _ => __xlate_raise("OverflowError", "repeated sequence is too long".to_string()),
    }
}
fn __xlate_py_binop(__op: &str, __a: __XlatePyVal, __b: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    // Numeric operations.
    if __xlate_py_is_num(&__a) && __xlate_py_is_num(&__b) {
        let __ai = __xlate_py_int_val(&__a);
        let __bi = __xlate_py_int_val(&__b);
        if let (Some(__x), Some(__y)) = (__ai, __bi) {
            let __both_bool = matches!(&__a, Bool(_)) && matches!(&__b, Bool(_));
            match __op {
                "+" | "-" | "*" | "<<" | ">>" | "|" | "&" | "^" => {
                    let __r = match __op {
                        "+" => __x.checked_add(__y),
                        "-" => __x.checked_sub(__y),
                        "*" => __x.checked_mul(__y),
                        "<<" => {
                            if __y < 0 {
                                __xlate_raise("ValueError", "negative shift count".to_string());
                            }
                            if __y > 10000 {
                                __xlate_raise("OverflowError", "shift count too large".to_string());
                            }
                            __x.checked_shl(__y as u32)
                        }
                        ">>" => {
                            if __y < 0 {
                                __xlate_raise("ValueError", "negative shift count".to_string());
                            }
                            if __y >= 128 {
                                Some(if __x < 0 { -1 } else { 0 })
                            } else {
                                Some(__x >> __y)
                            }
                        }
                        "|" => Some(__x | __y),
                        "&" => Some(__x & __y),
                        _ => Some(__x ^ __y),
                    };
                    return match __r {
                        Some(__v) => {
                            if __both_bool && matches!(__op, "|" | "&" | "^") {
                                Bool(__v != 0)
                            } else {
                                Int(__v)
                            }
                        }
                        None => __xlate_raise(
                            "OverflowError",
                            "integer result exceeds the modelled range".to_string(),
                        ),
                    };
                }
                "//" | "%" => {
                    if __y == 0 {
                        __xlate_raise(
                            "ZeroDivisionError",
                            if __op == "//" {
                                "integer division or modulo by zero".to_string()
                            } else {
                                "integer modulo by zero".to_string()
                            },
                        );
                    }
                    let (__q, __r) = __xlate_py_floor_divmod_i128(__x, __y);
                    return Int(if __op == "//" { __q } else { __r });
                }
                "/" => {
                    if __y == 0 {
                        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
                    }
                    return Float(__x as f64 / __y as f64);
                }
                "**" => {
                    if __y >= 0 {
                        if __y > 10000 {
                            __xlate_raise("OverflowError", "exponent too large".to_string());
                        }
                        return match __x.checked_pow(__y as u32) {
                            Some(__v) => Int(__v),
                            None => __xlate_raise(
                                "OverflowError",
                                "integer result exceeds the modelled range".to_string(),
                            ),
                        };
                    }
                    if __x == 0 {
                        __xlate_raise(
                            "ZeroDivisionError",
                            "0.0 cannot be raised to a negative power".to_string(),
                        );
                    }
                    return Float((__x as f64).powf(__y as f64));
                }
                _ => {}
            }
        }
        // Float path (at least one float operand).
        let __x = __xlate_py_num(&__a).unwrap();
        let __y = __xlate_py_num(&__b).unwrap();
        return match __op {
            "+" => Float(__x + __y),
            "-" => Float(__x - __y),
            "*" => Float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float division by zero".to_string());
                }
                Float(__x / __y)
            }
            "//" => {
                if __y == 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float floor division by zero".to_string(),
                    );
                }
                Float(__xlate_py_float_floordiv(__x, __y))
            }
            "%" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float modulo".to_string());
                }
                Float(__xlate_py_float_mod(__x, __y))
            }
            "**" => {
                if __x == 0.0 && __y < 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                let __r = __x.powf(__y);
                if __r.is_nan() && !__x.is_nan() && !__y.is_nan() {
                    // Negative base, fractional exponent: CPython
                    // returns a complex number, which PyVal does
                    // not model.
                    __xlate_raise(
                        "ValueError",
                        "negative number cannot be raised to a fractional power in the modelled value domain".to_string(),
                    );
                }
                Float(__r)
            }
            _ => __xlate_py_op_type_error(__op, &__a, &__b),
        };
    }
    match (__op, &__a, &__b) {
        ("+", Str(__x), Str(__y)) => return Str(format!("{}{}", __x, __y)),
        ("+", Bytes(__x), Bytes(__y)) => {
            let mut __out = __x.clone();
            __out.extend_from_slice(__y);
            return Bytes(__out);
        }
        ("+", List(__x), List(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return List(__out);
        }
        ("+", Tuple(__x), Tuple(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return Tuple(__out);
        }
        ("*", Str(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            let __chars: Vec<char> = __x.chars().collect();
            return Str(
                __xlate_py_repeat(&__chars, __xlate_py_int_val(&__b).unwrap())
                    .into_iter()
                    .collect(),
            );
        }
        ("*", _, Str(__y)) if __xlate_py_int_val(&__a).is_some() => {
            let __chars: Vec<char> = __y.chars().collect();
            return Str(
                __xlate_py_repeat(&__chars, __xlate_py_int_val(&__a).unwrap())
                    .into_iter()
                    .collect(),
            );
        }
        ("*", Bytes(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return Bytes(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, Bytes(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return Bytes(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("*", List(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return List(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, List(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return List(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("*", Tuple(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return Tuple(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, Tuple(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return Tuple(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("|", Set(__x), Set(__y)) => {
            let mut __out = __x.clone();
            for __item in __y {
                if !__out.iter().any(|__u| __xlate_py_eq(__u, __item)) {
                    __out.push(__item.clone());
                }
            }
            return Set(__out);
        }
        ("&", Set(__x), Set(__y)) => {
            return Set(__x
                .iter()
                .filter(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .cloned()
                .collect());
        }
        ("-", Set(__x), Set(__y)) => {
            return Set(__x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .cloned()
                .collect());
        }
        ("^", Set(__x), Set(__y)) => {
            let mut __out: Vec<__XlatePyVal> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .cloned()
                .collect();
            for __item in __y {
                if !__x.iter().any(|__u| __xlate_py_eq(__u, __item)) {
                    __out.push(__item.clone());
                }
            }
            return Set(__out);
        }
        ("|", Dict(__x), Dict(__y)) => {
            let mut __out = __x.clone();
            for (__k, __v) in __y {
                if let Some(__slot) = __out.iter_mut().find(|(__k2, _)| __xlate_py_eq(__k2, __k)) {
                    __slot.1 = __v.clone();
                } else {
                    __out.push((__k.clone(), __v.clone()));
                }
            }
            return Dict(__out);
        }
        ("/", Path(__x), Str(__y)) => {
            return Path(if __y.starts_with('/') {
                __y.clone()
            } else if __x.ends_with('/') {
                format!("{}{}", __x, __y)
            } else {
                format!("{}/{}", __x, __y)
            });
        }
        ("/", Path(__x), Path(__y)) => {
            return Path(if __y.starts_with('/') {
                __y.clone()
            } else if __x.ends_with('/') {
                format!("{}{}", __x, __y)
            } else {
                format!("{}/{}", __x, __y)
            });
        }
        ("%", Str(__fmt), _) => {
            return Str(__xlate_py_percent_format(__fmt, &__b));
        }
        _ => {}
    }
    __xlate_py_op_type_error(__op, &__a, &__b)
}
fn __xlate_py_percent_format(__fmt: &str, __arg: &__XlatePyVal) -> String {
    // CPython printf-style % formatting, common spec subset.
    let __args: Vec<__XlatePyVal> = match __arg {
        __XlatePyVal::Tuple(__xs) => __xs.clone(),
        __other => vec![__other.clone()],
    };
    let __chars: Vec<char> = __fmt.chars().collect();
    let mut __out = String::new();
    let mut __i = 0usize;
    let mut __ai = 0usize;
    while __i < __chars.len() {
        if __chars[__i] != '%' {
            __out.push(__chars[__i]);
            __i += 1;
            continue;
        }
        __i += 1;
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        if __chars[__i] == '%' {
            __out.push('%');
            __i += 1;
            continue;
        }
        // %(name) mapping key
        let mut __named: Option<String> = None;
        if __chars[__i] == '(' {
            let mut __name = String::new();
            __i += 1;
            while __i < __chars.len() && __chars[__i] != ')' {
                __name.push(__chars[__i]);
                __i += 1;
            }
            if __i >= __chars.len() {
                __xlate_raise("ValueError", "incomplete format key".to_string());
            }
            __i += 1;
            __named = Some(__name);
        }
        let mut __flags = String::new();
        while __i < __chars.len() && "#0- +".contains(__chars[__i]) {
            __flags.push(__chars[__i]);
            __i += 1;
        }
        let mut __width: Option<i128> = None;
        if __i < __chars.len() && __chars[__i] == '*' {
            __i += 1;
            match __args.get(__ai).and_then(__xlate_py_int_val) {
                Some(__w) => {
                    __width = Some(__w);
                    __ai += 1;
                }
                None => __xlate_raise("TypeError", "* wants int".to_string()),
            }
        } else {
            let mut __w = String::new();
            while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                __w.push(__chars[__i]);
                __i += 1;
            }
            if !__w.is_empty() {
                __width = __w.parse::<i128>().ok();
            }
        }
        let mut __prec: Option<i128> = None;
        if __i < __chars.len() && __chars[__i] == '.' {
            __i += 1;
            if __i < __chars.len() && __chars[__i] == '*' {
                __i += 1;
                match __args.get(__ai).and_then(__xlate_py_int_val) {
                    Some(__p) => {
                        __prec = Some(__p);
                        __ai += 1;
                    }
                    None => __xlate_raise("TypeError", "* wants int".to_string()),
                }
            } else {
                let mut __p = String::new();
                while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                    __p.push(__chars[__i]);
                    __i += 1;
                }
                __prec = Some(if __p.is_empty() {
                    0
                } else {
                    __p.parse::<i128>().unwrap_or(0)
                });
            }
        }
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        let __conv = __chars[__i];
        __i += 1;
        let __val: __XlatePyVal = match &__named {
            Some(__name) => match __arg {
                __XlatePyVal::Dict(__pairs) => match __pairs
                    .iter()
                    .find(|(__k, _)| matches!(__k, __XlatePyVal::Str(__s) if __s == __name))
                {
                    Some((_, __v)) => __v.clone(),
                    None => __xlate_raise("KeyError", __xlate_py_str_repr(__name)),
                },
                _ => __xlate_raise("TypeError", "format requires a mapping".to_string()),
            },
            None => match __args.get(__ai) {
                Some(__v) => {
                    __ai += 1;
                    __v.clone()
                }
                None => __xlate_raise(
                    "TypeError",
                    "not enough arguments for format string".to_string(),
                ),
            },
        };
        let __left = __flags.contains('-') || __width.is_some_and(|__w| __w < 0);
        let __width_abs = __width.map(|__w| __w.unsigned_abs() as usize).unwrap_or(0);
        let __zero = __flags.contains('0') && !__left;
        let __body: String = match __conv {
            's' => {
                let mut __s = __xlate_py_str(&__val);
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        __s = __s.chars().take(__p as usize).collect();
                    }
                }
                __s
            }
            'r' | 'a' => {
                let mut __s = __xlate_py_repr(&__val);
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        __s = __s.chars().take(__p as usize).collect();
                    }
                }
                __s
            }
            'd' | 'i' | 'u' => {
                let __n = match __xlate_py_int_val(&__val) {
                    Some(__n) => __n,
                    None => match &__val {
                        __XlatePyVal::Float(__f) => *__f as i128,
                        _ => __xlate_raise(
                            "TypeError",
                            format!(
                                "%{} format: a real number is required, not {}",
                                __conv,
                                __xlate_py_type_name(&__val)
                            ),
                        ),
                    },
                };
                let __sign = if __n < 0 {
                    "-"
                } else if __flags.contains('+') {
                    "+"
                } else if __flags.contains(' ') {
                    " "
                } else {
                    ""
                };
                let mut __digits = format!("{}", __n.unsigned_abs());
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        if __n == 0 && __p == 0 {
                            __digits = String::new();
                        } else {
                            while (__digits.len() as i128) < __p {
                                __digits = format!("0{}", __digits);
                            }
                        }
                    }
                }
                format!("{}{}", __sign, __digits)
            }
            'x' | 'X' | 'o' => {
                let __n = match __xlate_py_int_val(&__val) {
                    Some(__n) => __n,
                    None => __xlate_raise(
                        "TypeError",
                        format!(
                            "%{} format: an integer is required, not {}",
                            __conv,
                            __xlate_py_type_name(&__val)
                        ),
                    ),
                };
                let __digits = match __conv {
                    'x' => format!("{:x}", __n.unsigned_abs()),
                    'X' => format!("{:X}", __n.unsigned_abs()),
                    _ => format!("{:o}", __n.unsigned_abs()),
                };
                let __prefix = if __flags.contains('#') && __n != 0 {
                    match __conv {
                        'x' => "0x",
                        'X' => "0X",
                        _ => "0o",
                    }
                } else {
                    ""
                };
                let __sign = if __n < 0 {
                    "-"
                } else if __flags.contains('+') {
                    "+"
                } else if __flags.contains(' ') {
                    " "
                } else {
                    ""
                };
                format!("{}{}{}", __sign, __prefix, __digits)
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                let __x = match __xlate_py_num(&__val) {
                    Some(__x) => __x,
                    None => __xlate_raise(
                        "TypeError",
                        format!("must be real number, not {}", __xlate_py_type_name(&__val)),
                    ),
                };
                let __p = __prec.filter(|__p| *__p >= 0).map(|__p| __p as usize);
                let __s = match __conv {
                    'f' | 'F' => format!("{:.*}", __p.unwrap_or(6), __x),
                    'e' | 'E' => {
                        let __raw = format!("{:.*e}", __p.unwrap_or(6), __x);
                        let __fixed = match __raw.split_once('e') {
                            Some((__m, __e)) => {
                                let __exp: i64 = __e.parse().unwrap_or(0);
                                format!(
                                    "{}e{}{:02}",
                                    __m,
                                    if __exp < 0 { "-" } else { "+" },
                                    __exp.abs()
                                )
                            }
                            None => __raw,
                        };
                        if __conv == 'E' {
                            __fixed.to_uppercase()
                        } else {
                            __fixed
                        }
                    }
                    _ => {
                        // %g: significant digits, strip trailing zeros.
                        let __sig = __p.unwrap_or(6).max(1);
                        if __x == 0.0 {
                            "0".to_string()
                        } else {
                            let __exp = __x.abs().log10().floor() as i64;
                            if __exp < -4 || __exp >= __sig as i64 {
                                let __raw = format!("{:.*e}", __sig - 1, __x);
                                match __raw.split_once('e') {
                                    Some((__m, __e)) => {
                                        let __m = __m.trim_end_matches('0').trim_end_matches('.');
                                        let __exp2: i64 = __e.parse().unwrap_or(0);
                                        format!(
                                            "{}e{}{:02}",
                                            __m,
                                            if __exp2 < 0 { "-" } else { "+" },
                                            __exp2.abs()
                                        )
                                    }
                                    None => __raw,
                                }
                            } else {
                                let __dec = (__sig as i64 - 1 - __exp).max(0) as usize;
                                let __raw = format!("{:.*}", __dec, __x);
                                if __raw.contains('.') {
                                    __raw
                                        .trim_end_matches('0')
                                        .trim_end_matches('.')
                                        .to_string()
                                } else {
                                    __raw
                                }
                            }
                        }
                    }
                };
                let __s = if __conv == 'G' {
                    __s.to_uppercase()
                } else {
                    __s
                };
                if !__s.starts_with('-') && __flags.contains('+') {
                    format!("+{}", __s)
                } else if !__s.starts_with('-') && __flags.contains(' ') {
                    format!(" {}", __s)
                } else {
                    __s
                }
            }
            'c' => match &__val {
                __XlatePyVal::Str(__s) if __s.chars().count() == 1 => __s.clone(),
                _ => match __xlate_py_int_val(&__val) {
                    Some(__n) if __n >= 0 && __n <= 0x10FFFF => match char::from_u32(__n as u32) {
                        Some(__c) => __c.to_string(),
                        None => __xlate_raise(
                            "OverflowError",
                            "%c arg not in range(0x110000)".to_string(),
                        ),
                    },
                    _ => __xlate_raise("TypeError", "%c requires int or char".to_string()),
                },
            },
            _ => __xlate_raise(
                "ValueError",
                format!("unsupported format character '{}'", __conv),
            ),
        };
        let __pad = __width_abs.saturating_sub(__body.chars().count());
        if __pad == 0 {
            __out.push_str(&__body);
        } else if __left {
            __out.push_str(&__body);
            __out.push_str(&" ".repeat(__pad));
        } else if __zero
            && matches!(
                __conv,
                'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G'
            )
        {
            // Zero-pad after any sign/prefix.
            let __split = __body
                .find(|__c: char| __c.is_ascii_digit() || __c == '.')
                .unwrap_or(__body.len());
            let (__head, __tail) = __body.split_at(__split);
            __out.push_str(__head);
            __out.push_str(&"0".repeat(__pad));
            __out.push_str(__tail);
        } else {
            __out.push_str(&" ".repeat(__pad));
            __out.push_str(&__body);
        }
    }
    if __named_is_none(&__fmt) && __ai < __args.len() && !matches!(__arg, __XlatePyVal::Tuple(_)) {
        // Single non-tuple argument consumed exactly once is fine;
        // extra tuple items are an error in CPython.
    }
    if matches!(__arg, __XlatePyVal::Tuple(_)) && __ai < __args.len() {
        __xlate_raise(
            "TypeError",
            "not all arguments converted during string formatting".to_string(),
        );
    }
    __out
}
fn __named_is_none(__fmt: &str) -> bool {
    !__fmt.contains("%(")
}
fn __xlate_py_unary(__op: &str, __a: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    match __op {
        "not" => Bool(!__xlate_py_truthy(&__a)),
        "-" | "+" => match &__a {
            Bool(__b) => Int(if __op == "-" {
                -(*__b as i128)
            } else {
                *__b as i128
            }),
            Int(__n) => {
                if __op == "-" {
                    match __n.checked_neg() {
                        Some(__v) => Int(__v),
                        None => __xlate_raise(
                            "OverflowError",
                            "integer result exceeds the modelled range".to_string(),
                        ),
                    }
                } else {
                    Int(*__n)
                }
            }
            Float(__f) => Float(if __op == "-" { -*__f } else { *__f }),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "bad operand type for unary {}: '{}'",
                    __op,
                    __xlate_py_type_name(&__a)
                ),
            ),
        },
        "~" => match __xlate_py_int_val(&__a) {
            Some(__n) => Int(!__n),
            None => __xlate_raise(
                "TypeError",
                format!(
                    "bad operand type for unary ~: '{}'",
                    __xlate_py_type_name(&__a)
                ),
            ),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "bad operand type for unary {}: '{}'",
                __op,
                __xlate_py_type_name(&__a)
            ),
        ),
    }
}
fn __xlate_py_index_of(__v: &__XlatePyVal, __len: usize, __kind: &str) -> usize {
    let __n = match __xlate_py_int_val(__v) {
        Some(__n) => __n,
        None => __xlate_raise(
            "TypeError",
            format!(
                "{} indices must be integers or slices, not {}",
                __kind,
                __xlate_py_type_name(__v)
            ),
        ),
    };
    let __idx = if __n < 0 { __n + __len as i128 } else { __n };
    if __idx < 0 || __idx >= __len as i128 {
        __xlate_raise("IndexError", format!("{} index out of range", __kind));
    }
    __idx as usize
}
fn __xlate_py_subscript(__container: __XlatePyVal, __index: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    match &__container {
        List(__xs) => {
            let __i = __xlate_py_index_of(&__index, __xs.len(), "list");
            __xs[__i].clone()
        }
        Tuple(__xs) => {
            let __i = __xlate_py_index_of(&__index, __xs.len(), "tuple");
            __xs[__i].clone()
        }
        Str(__s) => {
            let __chars: Vec<char> = __s.chars().collect();
            let __i = __xlate_py_index_of(&__index, __chars.len(), "string");
            Str(__chars[__i].to_string())
        }
        Bytes(__b) => {
            let __i = __xlate_py_index_of(&__index, __b.len(), "index");
            Int(__b[__i] as i128)
        }
        Dict(__pairs) => match __pairs.iter().find(|(__k, _)| __xlate_py_eq(__k, &__index)) {
            Some((_, __v)) => __v.clone(),
            None => __xlate_raise("KeyError", __xlate_py_repr(&__index)),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "'{}' object is not subscriptable",
                __xlate_py_type_name(&__container)
            ),
        ),
    }
}

fn __xlate_py_attr(__recv: __XlatePyVal, __name: &str) -> __XlatePyVal {
    // Attribute read on a modelled value (batch27).  Object
    // fields were captured at recording/conversion time; a
    // missing field is an AttributeError, as in CPython, except
    // that a modelled pure method name yields a bound-method
    // placeholder (truthy, never equal to a data value).
    use __XlatePyVal::*;
    let __no_attr = |__recv: &__XlatePyVal| -> ! {
        __xlate_raise(
            "AttributeError",
            format!(
                "'{}' object has no attribute '{}'",
                __xlate_py_type_name(__recv),
                __name
            ),
        )
    };
    match &__recv {
        Object(_, __t, __fields, _) => {
            if let Some((_, __v)) = __fields.iter().find(|(__k, _)| __k == __name) {
                return __v.clone();
            }
            if __name == "__class__" {
                return Repr(format!("<class '{}'>", __t), "type".to_string());
            }
            if __name == "__dict__" {
                return Dict(
                    __fields
                        .iter()
                        .filter(|(__k, _)| !__k.starts_with("__xlate_"))
                        .map(|(__k, __v)| (Str(__k.clone()), __v.clone()))
                        .collect(),
                );
            }
            match __name {
                "to_dict" | "copy" | "pair" | "is_subset" | "is_superset" | "is_strict_subset"
                | "is_strict_superset" | "is_empty" | "keys" | "values" | "items" | "get" => Repr(
                    format!("<bound method {}.{}>", __t, __name),
                    "method".to_string(),
                ),
                _ => __no_attr(&__recv),
            }
        }
        Dict(_) => match __name {
            "get" | "keys" | "values" | "items" | "copy" | "pop" | "setdefault" => Repr(
                format!("<built-in method {} of dict object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        List(_) => match __name {
            "count" | "index" | "copy" | "append" | "extend" | "insert" | "pop" | "remove"
            | "clear" | "sort" | "reverse" => Repr(
                format!("<built-in method {} of list object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Tuple(_) => match __name {
            "count" | "index" => Repr(
                format!("<built-in method {} of tuple object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Set(_) => match __name {
            "union"
            | "intersection"
            | "difference"
            | "symmetric_difference"
            | "issubset"
            | "issuperset"
            | "isdisjoint"
            | "copy"
            | "add"
            | "discard"
            | "remove"
            | "clear"
            | "pop" => Repr(
                format!("<built-in method {} of set object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Str(_) => match __name {
            "upper" | "lower" | "title" | "capitalize" | "swapcase" | "strip" | "lstrip"
            | "rstrip" | "split" | "rsplit" | "splitlines" | "join" | "replace" | "startswith"
            | "endswith" | "find" | "rfind" | "index" | "rindex" | "count" | "format"
            | "encode" | "zfill" | "ljust" | "rjust" | "center" | "isdigit" | "isdecimal"
            | "isalpha" | "isalnum" | "isspace" | "isupper" | "islower" | "istitle"
            | "isidentifier" | "casefold" => Repr(
                format!("<built-in method {} of str object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Bytes(_) => Repr(
            format!("<built-in method {} of bytes object>", __name),
            "builtin_function_or_method".to_string(),
        ),
        Int(__n) => match __name {
            "real" | "numerator" => Int(*__n),
            "imag" => Int(0),
            "denominator" => Int(1),
            "bit_length" | "to_bytes" => Repr(
                format!("<built-in method {} of int object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Bool(__b) => match __name {
            "real" | "numerator" => Int(if *__b { 1 } else { 0 }),
            "imag" => Int(0),
            "denominator" => Int(1),
            _ => __no_attr(&__recv),
        },
        Float(__f) => match __name {
            "real" => Float(*__f),
            "imag" => Float(0.0),
            "is_integer" | "hex" => Repr(
                format!("<built-in method {} of float object>", __name),
                "builtin_function_or_method".to_string(),
            ),
            _ => __no_attr(&__recv),
        },
        Path(__p) => {
            let __base = __p.rsplit('/').next().unwrap_or(__p.as_str());
            match __name {
                "name" => Str(__base.to_string()),
                "stem" => Str(match __base.rfind('.') {
                    Some(__i) if __i > 0 => __base[..__i].to_string(),
                    _ => __base.to_string(),
                }),
                "suffix" => Str(match __base.rfind('.') {
                    Some(__i) if __i > 0 => __base[__i..].to_string(),
                    _ => String::new(),
                }),
                "parent" => Path(match __p.rfind('/') {
                    Some(0) => "/".to_string(),
                    Some(__i) => __p[..__i].to_string(),
                    None => ".".to_string(),
                }),
                _ => __no_attr(&__recv),
            }
        }
        _ => __no_attr(&__recv),
    }
}
fn __xlate_py_slice_indices(
    __len: i128,
    __start: Option<i128>,
    __stop: Option<i128>,
    __step: i128,
) -> Vec<usize> {
    // CPython slice index computation.
    let mut __out = Vec::new();
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    if __step > 0 {
        let __lo = match __start {
            None => 0,
            Some(__s) if __s < 0 => (__s + __len).max(0),
            Some(__s) => __s.min(__len),
        };
        let __hi = match __stop {
            None => __len,
            Some(__s) if __s < 0 => (__s + __len).max(0),
            Some(__s) => __s.min(__len),
        };
        let mut __i = __lo;
        while __i < __hi {
            __out.push(__i as usize);
            __i += __step;
        }
    } else {
        let __lo = match __start {
            None => __len - 1,
            Some(__s) if __s < 0 => __s + __len,
            Some(__s) => __s.min(__len - 1),
        };
        let __hi = match __stop {
            None => -1,
            Some(__s) if __s < 0 => __s + __len,
            Some(__s) => __s.min(__len - 1),
        };
        let mut __i = __lo;
        while __i > __hi {
            if __i >= 0 {
                __out.push(__i as usize);
            }
            __i += __step;
        }
    }
    __out
}
fn __xlate_py_slice(
    __container: __XlatePyVal,
    __start: Option<__XlatePyVal>,
    __stop: Option<__XlatePyVal>,
    __step: Option<__XlatePyVal>,
) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __bound = |__v: &Option<__XlatePyVal>| -> Option<i128> {
        match __v {
            None => None,
            Some(Null) => None,
            Some(__other) => match __xlate_py_int_val(__other) {
                Some(__n) => Some(__n),
                None => __xlate_raise(
                    "TypeError",
                    format!("slice indices must be integers or None or have an __index__ method"),
                ),
            },
        }
    };
    let __start = __bound(&__start);
    let __stop = __bound(&__stop);
    let __step = __bound(&__step).unwrap_or(1);
    match &__container {
        List(__xs) => List(
            __xlate_py_slice_indices(__xs.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __xs[__i].clone())
                .collect(),
        ),
        Tuple(__xs) => Tuple(
            __xlate_py_slice_indices(__xs.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __xs[__i].clone())
                .collect(),
        ),
        Str(__s) => {
            let __chars: Vec<char> = __s.chars().collect();
            Str(
                __xlate_py_slice_indices(__chars.len() as i128, __start, __stop, __step)
                    .into_iter()
                    .map(|__i| __chars[__i])
                    .collect(),
            )
        }
        Bytes(__b) => Bytes(
            __xlate_py_slice_indices(__b.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __b[__i])
                .collect(),
        ),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "'{}' object is not subscriptable",
                __xlate_py_type_name(&__container)
            ),
        ),
    }
}
fn __xlate_py_len(__v: &__XlatePyVal) -> i128 {
    use __XlatePyVal::*;
    match __v {
        Str(__s) => __s.chars().count() as i128,
        Bytes(__b) => __b.len() as i128,
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.len() as i128,
        Dict(__pairs) => __pairs.len() as i128,
        Object(_, __t, __fields, _) if __t == "Embed" => {
            // discord.py Embed.__len__: total characters of
            // title, description, footer text, author name and
            // every field name/value.
            let __chars = |__v: Option<&__XlatePyVal>| match __v {
                Some(Str(__s)) => __s.chars().count() as i128,
                _ => 0,
            };
            let __field = |__n: &str| {
                __fields
                    .iter()
                    .find(|(__k, _)| __k == __n)
                    .map(|(_, __v)| __v)
            };
            let __proxy = |__n: &str, __sub: &str| match __field(__n) {
                Some(Object(_, _, __pf, _)) => __chars(
                    __pf.iter()
                        .find(|(__k, _)| __k == __sub)
                        .map(|(_, __v)| __v),
                ),
                _ => 0,
            };
            let mut __total = __chars(__field("title"))
                + __chars(__field("description"))
                + __proxy("footer", "text")
                + __proxy("author", "name");
            if let Some(List(__xs)) = __field("fields") {
                for __f in __xs {
                    if let Object(_, _, __pf, _) = __f {
                        for __sub in ["name", "value"] {
                            __total += __chars(
                                __pf.iter()
                                    .find(|(__k, _)| __k == __sub)
                                    .map(|(_, __v)| __v),
                            );
                        }
                    }
                }
            }
            __total
        }
        _ => __xlate_raise(
            "TypeError",
            format!(
                "object of type '{}' has no len()",
                __xlate_py_type_name(__v)
            ),
        ),
    }
}
fn __xlate_py_to_int(__v: &__XlatePyVal) -> i128 {
    use __XlatePyVal::*;
    match __v {
        Bool(__b) => *__b as i128,
        Int(__n) => *__n,
        Float(__f) => {
            if __f.is_nan() {
                __xlate_raise(
                    "ValueError",
                    "cannot convert float NaN to integer".to_string(),
                );
            }
            if __f.is_infinite() {
                __xlate_raise(
                    "OverflowError",
                    "cannot convert float infinity to integer".to_string(),
                );
            }
            *__f as i128
        }
        Str(__s) => {
            let __t = __s.trim().replace('_', "");
            let (__sign, __digits) = if let Some(__rest) = __t.strip_prefix('-') {
                (-1i128, __rest)
            } else if let Some(__rest) = __t.strip_prefix('+') {
                (1i128, __rest)
            } else {
                (1i128, __t.as_str())
            };
            if __digits.is_empty() || !__digits.chars().all(|__c| __c.is_ascii_digit()) {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "invalid literal for int() with base 10: {}",
                        __xlate_py_str_repr(__s)
                    ),
                );
            }
            match __digits.parse::<i128>() {
                Ok(__n) => __sign * __n,
                Err(_) => __xlate_raise(
                    "OverflowError",
                    "integer literal exceeds the modelled range".to_string(),
                ),
            }
        }
        Bytes(__b) => match std::str::from_utf8(__b) {
            Ok(__s) => __xlate_py_to_int(&Str(__s.to_string())),
            Err(_) => __xlate_raise("ValueError", "invalid literal for int()".to_string()),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "int() argument must be a string, a bytes-like object or a real number, not '{}'",
                __xlate_py_type_name(__v)
            ),
        ),
    }
}
fn __xlate_py_to_float(__v: &__XlatePyVal) -> f64 {
    use __XlatePyVal::*;
    match __v {
        Bool(__b) => *__b as i128 as f64,
        Int(__n) => *__n as f64,
        Float(__f) => *__f,
        Str(__s) => {
            let __t = __s.trim().replace('_', "");
            let __low = __t.to_lowercase();
            match __low.as_str() {
                "inf" | "+inf" | "infinity" | "+infinity" => return f64::INFINITY,
                "-inf" | "-infinity" => return f64::NEG_INFINITY,
                "nan" | "+nan" | "-nan" => return f64::NAN,
                _ => {}
            }
            match __t.parse::<f64>() {
                Ok(__f) => __f,
                Err(_) => __xlate_raise(
                    "ValueError",
                    format!(
                        "could not convert string to float: {}",
                        __xlate_py_str_repr(__s)
                    ),
                ),
            }
        }
        Bytes(__b) => match std::str::from_utf8(__b) {
            Ok(__s) => __xlate_py_to_float(&Str(__s.to_string())),
            Err(_) => __xlate_raise("ValueError", "could not convert bytes to float".to_string()),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "float() argument must be a string or a real number, not '{}'",
                __xlate_py_type_name(__v)
            ),
        ),
    }
}
fn __xlate_py_builtin(__name: &str, __args: Vec<__XlatePyVal>) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __arity = |__lo: usize, __hi: usize| {
        if __args.len() < __lo || __args.len() > __hi {
            __xlate_raise(
                "TypeError",
                format!(
                    "{}() takes from {} to {} positional arguments but {} were given",
                    __name,
                    __lo,
                    __hi,
                    __args.len()
                ),
            );
        }
    };
    match __name {
        "len" => {
            __arity(1, 1);
            Int(__xlate_py_len(&__args[0]))
        }
        "bool" => {
            __arity(0, 1);
            Bool(__args.first().is_some_and(__xlate_py_truthy))
        }
        "int" => {
            __arity(0, 2);
            if __args.is_empty() {
                return Int(0);
            }
            if __args.len() == 2 {
                let __base = __xlate_py_to_int(&__args[1]);
                let __s = match &__args[0] {
                    Str(__s) => __s.trim().replace('_', ""),
                    Bytes(__b) => String::from_utf8_lossy(__b).trim().replace('_', ""),
                    _ => __xlate_raise(
                        "TypeError",
                        "int() can't convert non-string with explicit base".to_string(),
                    ),
                };
                if __base == 0 {
                    let __t = __s.trim_start_matches(['+', '-']);
                    let __detected = if __t.starts_with("0x") || __t.starts_with("0X") {
                        16
                    } else if __t.starts_with("0o") || __t.starts_with("0O") {
                        8
                    } else if __t.starts_with("0b") || __t.starts_with("0B") {
                        2
                    } else {
                        10
                    };
                    return __xlate_py_builtin("int", vec![Str(__s), Int(__detected)]);
                }
                if !(2..=36).contains(&__base) {
                    __xlate_raise(
                        "ValueError",
                        "int() base must be >= 2 and <= 36, or 0".to_string(),
                    );
                }
                let (__sign, __digits) = if let Some(__r) = __s.strip_prefix('-') {
                    (-1i128, __r)
                } else if let Some(__r) = __s.strip_prefix('+') {
                    (1i128, __r)
                } else {
                    (1i128, __s.as_str())
                };
                let __digits = match __base {
                    16 => __digits
                        .strip_prefix("0x")
                        .or_else(|| __digits.strip_prefix("0X"))
                        .unwrap_or(__digits),
                    8 => __digits
                        .strip_prefix("0o")
                        .or_else(|| __digits.strip_prefix("0O"))
                        .unwrap_or(__digits),
                    2 => __digits
                        .strip_prefix("0b")
                        .or_else(|| __digits.strip_prefix("0B"))
                        .unwrap_or(__digits),
                    _ => __digits,
                };
                return match i128::from_str_radix(__digits, __base as u32) {
                    Ok(__n) => Int(__sign * __n),
                    Err(_) => __xlate_raise(
                        "ValueError",
                        format!(
                            "invalid literal for int() with base {}: {}",
                            __base,
                            __xlate_py_repr(&__args[0])
                        ),
                    ),
                };
            }
            Int(__xlate_py_to_int(&__args[0]))
        }
        "float" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Float(0.0);
            }
            Float(__xlate_py_to_float(&__args[0]))
        }
        "str" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Str(String::new());
            }
            Str(__xlate_py_str(&__args[0]))
        }
        "repr" => {
            __arity(1, 1);
            Str(__xlate_py_repr(&__args[0]))
        }
        "abs" => {
            __arity(1, 1);
            match &__args[0] {
                Bool(__b) => Int(*__b as i128),
                Int(__n) => match __n.checked_abs() {
                    Some(__v) => Int(__v),
                    None => __xlate_raise(
                        "OverflowError",
                        "integer result exceeds the modelled range".to_string(),
                    ),
                },
                Float(__f) => Float(__f.abs()),
                _ => __xlate_raise(
                    "TypeError",
                    format!(
                        "bad operand type for abs(): '{}'",
                        __xlate_py_type_name(&__args[0])
                    ),
                ),
            }
        }
        "round" => {
            __arity(1, 2);
            let __ndigits: Option<i128> = match __args.get(1) {
                None | Some(Null) => None,
                Some(__v) => Some(__xlate_py_to_int(__v)),
            };
            match (&__args[0], __ndigits) {
                (Bool(__b), None) => Int(*__b as i128),
                (Int(__n), None) => Int(*__n),
                (Int(__n), Some(__d)) => {
                    if __d >= 0 {
                        Int(*__n)
                    } else {
                        let __factor = 10i128.checked_pow((-__d) as u32);
                        match __factor {
                            Some(__f) => {
                                let (__q, __r) = __xlate_py_floor_divmod_i128(*__n, __f);
                                let __half = __f / 2;
                                let __rounded = if __r > __half || (__r == __half && __q % 2 != 0) {
                                    __q + 1
                                } else {
                                    __q
                                };
                                Int(__rounded * __f)
                            }
                            None => Int(0),
                        }
                    }
                }
                _ => {
                    let __x = __xlate_py_to_float(&__args[0]);
                    match __ndigits {
                        None => {
                            if __x.is_nan() {
                                __xlate_raise(
                                    "ValueError",
                                    "cannot convert float NaN to integer".to_string(),
                                );
                            }
                            if __x.is_infinite() {
                                __xlate_raise(
                                    "OverflowError",
                                    "cannot convert float infinity to integer".to_string(),
                                );
                            }
                            Int(__x.round_ties_even() as i128)
                        }
                        Some(__d) => {
                            // CPython round uses correct decimal
                            // rounding of the binary value; the
                            // scale-and-ties-even form matches for
                            // the common range.
                            let __factor = 10f64.powi(__d.clamp(-300, 300) as i32);
                            Float((__x * __factor).round_ties_even() / __factor)
                        }
                    }
                }
            }
        }
        "divmod" => {
            __arity(2, 2);
            let __q = __xlate_py_binop("//", __args[0].clone(), __args[1].clone());
            let __r = __xlate_py_binop("%", __args[0].clone(), __args[1].clone());
            Tuple(vec![__q, __r])
        }
        "chr" => {
            __arity(1, 1);
            let __n = __xlate_py_to_int(&__args[0]);
            if __n < 0 || __n > 0x10FFFF {
                __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string());
            }
            match char::from_u32(__n as u32) {
                Some(__c) => Str(__c.to_string()),
                None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
            }
        }
        "ord" => {
            __arity(1, 1);
            match &__args[0] {
                Str(__s) if __s.chars().count() == 1 => Int(__s.chars().next().unwrap() as i128),
                Bytes(__b) if __b.len() == 1 => Int(__b[0] as i128),
                Str(__s) => __xlate_raise(
                    "TypeError",
                    format!(
                        "ord() expected a character, but string of length {} found",
                        __s.chars().count()
                    ),
                ),
                _ => __xlate_raise(
                    "TypeError",
                    format!(
                        "ord() expected string of length 1, but {} found",
                        __xlate_py_type_name(&__args[0])
                    ),
                ),
            }
        }
        "hex" | "oct" | "bin" => {
            __arity(1, 1);
            let __n = match __xlate_py_int_val(&__args[0]) {
                Some(__n) => __n,
                None => __xlate_raise(
                    "TypeError",
                    format!(
                        "'{}' object cannot be interpreted as an integer",
                        __xlate_py_type_name(&__args[0])
                    ),
                ),
            };
            let (__prefix, __digits) = match __name {
                "hex" => ("0x", format!("{:x}", __n.unsigned_abs())),
                "oct" => ("0o", format!("{:o}", __n.unsigned_abs())),
                _ => ("0b", format!("{:b}", __n.unsigned_abs())),
            };
            Str(format!(
                "{}{}{}",
                if __n < 0 { "-" } else { "" },
                __prefix,
                __digits
            ))
        }
        "min" | "max" => {
            if __args.is_empty() {
                __xlate_raise(
                    "TypeError",
                    format!("{} expected at least 1 argument, got 0", __name),
                );
            }
            let __items: Vec<__XlatePyVal> = if __args.len() == 1 {
                __xlate_py_items(__args[0].clone())
            } else {
                __args.clone()
            };
            if __items.is_empty() {
                __xlate_raise(
                    "ValueError",
                    format!("{}() iterable argument is empty", __name),
                );
            }
            let mut __best = __items[0].clone();
            for __item in &__items[1..] {
                let __ord = match __xlate_py_cmp(__item, &__best) {
                    Some(__o) => __o,
                    None => {
                        if __xlate_py_is_num(__item) && __xlate_py_is_num(&__best) {
                            continue;
                        }
                        __xlate_raise(
                            "TypeError",
                            format!(
                                "'<' not supported between instances of '{}' and '{}'",
                                __xlate_py_type_name(__item),
                                __xlate_py_type_name(&__best)
                            ),
                        );
                    }
                };
                let __take = if __name == "min" {
                    __ord == std::cmp::Ordering::Less
                } else {
                    __ord == std::cmp::Ordering::Greater
                };
                if __take {
                    __best = __item.clone();
                }
            }
            __best
        }
        "sum" => {
            __arity(1, 2);
            let mut __acc = __args.get(1).cloned().unwrap_or(Int(0));
            for __item in __xlate_py_items(__args[0].clone()) {
                __acc = __xlate_py_binop("+", __acc, __item);
            }
            __acc
        }
        "sorted" => {
            __arity(1, 1);
            __xlate_py_sorted_of(__args[0].clone())
        }
        "reversed" => {
            __arity(1, 1);
            match &__args[0] {
                Str(__s) => Str(__s.chars().rev().collect()),
                Bytes(__b) => Bytes(__b.iter().rev().cloned().collect()),
                List(__xs) | Tuple(__xs) => List(__xs.iter().rev().cloned().collect()),
                Dict(__pairs) => List(__pairs.iter().rev().map(|(__k, _)| __k.clone()).collect()),
                _ => __xlate_raise(
                    "TypeError",
                    format!(
                        "'{}' object is not reversible",
                        __xlate_py_type_name(&__args[0])
                    ),
                ),
            }
        }
        "any" | "all" => {
            __arity(1, 1);
            let __items = __xlate_py_items(__args[0].clone());
            Bool(if __name == "any" {
                __items.iter().any(__xlate_py_truthy)
            } else {
                __items.iter().all(__xlate_py_truthy)
            })
        }
        "bytes" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Bytes(Vec::new());
            }
            match &__args[0] {
                Bytes(__b) => Bytes(__b.clone()),
                Str(__s) => Bytes(__s.as_bytes().to_vec()),
                Int(__n) => {
                    if *__n < 0 {
                        __xlate_raise("ValueError", "negative count".to_string());
                    }
                    Bytes(vec![0u8; (*__n).min(100_000_000) as usize])
                }
                __other => {
                    let mut __out = Vec::new();
                    for __item in __xlate_py_items(__other.clone()) {
                        match __xlate_py_int_val(&__item) {
                            Some(__n) if (0..=255).contains(&__n) => __out.push(__n as u8),
                            _ => __xlate_raise(
                                "ValueError",
                                "bytes must be in range(0, 256)".to_string(),
                            ),
                        }
                    }
                    Bytes(__out)
                }
            }
        }
        _ => __xlate_raise("NameError", format!("name '{}' is not defined", __name)),
    }
}
fn __xlate_py_method(
    __recv: __XlatePyVal,
    __name: &str,
    __args: Vec<__XlatePyVal>,
) -> __XlatePyVal {
    // Pure methods on modelled values (no mutation: the
    // converter only emits this for methods whose result is a
    // new value, so cloning the receiver is exact).
    use __XlatePyVal::*;
    let __no_attr = |__recv: &__XlatePyVal| -> ! {
        __xlate_raise(
            "AttributeError",
            format!(
                "'{}' object has no attribute '{}'",
                __xlate_py_type_name(__recv),
                __name
            ),
        )
    };
    match (&__recv, __name) {
        (Dict(__pairs), "get") => {
            if __args.is_empty() || __args.len() > 2 {
                __xlate_raise(
                    "TypeError",
                    format!("get expected at most 2 arguments, got {}", __args.len()),
                );
            }
            match __pairs
                .iter()
                .find(|(__k, _)| __xlate_py_eq(__k, &__args[0]))
            {
                Some((_, __v)) => __v.clone(),
                None => __args.get(1).cloned().unwrap_or(Null),
            }
        }
        (Dict(__pairs), "keys") => List(__pairs.iter().map(|(__k, _)| __k.clone()).collect()),
        (Dict(__pairs), "values") => List(__pairs.iter().map(|(_, __v)| __v.clone()).collect()),
        (Dict(__pairs), "items") => List(
            __pairs
                .iter()
                .map(|(__k, __v)| Tuple(vec![__k.clone(), __v.clone()]))
                .collect(),
        ),
        (Dict(_), "copy") => __recv.clone(),
        (List(_), "copy") => __recv.clone(),
        (Set(_), "copy") => __recv.clone(),
        (List(__xs), "count") | (Tuple(__xs), "count") => {
            if __args.len() != 1 {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "count() takes exactly one argument ({} given)",
                        __args.len()
                    ),
                );
            }
            Int(__xs
                .iter()
                .filter(|__x| __xlate_py_eq(__x, &__args[0]))
                .count() as i128)
        }
        (List(__xs), "index") | (Tuple(__xs), "index") => {
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v)).unwrap_or(0);
            let __stop = __args
                .get(2)
                .map(|__v| __xlate_py_to_int(__v))
                .unwrap_or(__xs.len() as i128);
            let __lo = if __start < 0 {
                (__start + __xs.len() as i128).max(0)
            } else {
                __start.min(__xs.len() as i128)
            };
            let __hi = if __stop < 0 {
                (__stop + __xs.len() as i128).max(0)
            } else {
                __stop.min(__xs.len() as i128)
            };
            let mut __i = __lo;
            while __i < __hi {
                if __xlate_py_eq(&__xs[__i as usize], &__args[0]) {
                    return Int(__i);
                }
                __i += 1;
            }
            __xlate_raise(
                "ValueError",
                format!("{} is not in list", __xlate_py_repr(&__args[0])),
            )
        }
        (Set(__xs), "union") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                for __item in __xlate_py_items(__arg.clone()) {
                    if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
                        __out.push(__item);
                    }
                }
            }
            Set(__out)
        }
        (Set(__xs), "intersection") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                let __items = __xlate_py_items(__arg.clone());
                __out.retain(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w)));
            }
            Set(__out)
        }
        (Set(__xs), "difference") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                let __items = __xlate_py_items(__arg.clone());
                __out.retain(|__u| !__items.iter().any(|__w| __xlate_py_eq(__u, __w)));
            }
            Set(__out)
        }
        (Set(__xs), "symmetric_difference") => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __out: Vec<__XlatePyVal> = __xs
                .iter()
                .filter(|__u| !__items.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .cloned()
                .collect();
            for __item in __items {
                if !__xs.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
                    __out.push(__item);
                }
            }
            Set(__out)
        }
        (Set(__xs), "issubset") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(
                __xs.iter()
                    .all(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w))),
            )
        }
        (Set(__xs), "issuperset") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(
                __items
                    .iter()
                    .all(|__u| __xs.iter().any(|__w| __xlate_py_eq(__u, __w))),
            )
        }
        (Set(__xs), "isdisjoint") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(
                !__xs
                    .iter()
                    .any(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w))),
            )
        }
        (Str(__s), _) => __xlate_py_str_method(__s, __name, &__args),
        (Bytes(__b), _) => __xlate_py_bytes_method(__b, __name, &__args),
        (Int(__n), "bit_length") => Int(if *__n == 0 {
            0
        } else {
            128 - __n.unsigned_abs().leading_zeros() as i128
        }),
        (Float(__f), "is_integer") => Bool(__f.fract() == 0.0 && __f.is_finite()),
        (Object(_, __t, __fields, _), __m) => {
            // Modelled object methods (batch27): the payload
            // dict captured at conversion time backs to_dict();
            // flag objects answer subset questions from their
            // value field; PermissionOverwrite.pair() rebuilds
            // the two Permissions objects from the captured
            // allow/deny bitfields.
            let __field = |__n: &str| {
                __fields
                    .iter()
                    .find(|(__k, _)| __k == __n)
                    .map(|(_, __v)| __v.clone())
            };
            match __m {
                "to_dict" => match __field("__xlate_dict") {
                    Some(__d) => __d,
                    None => __no_attr(&__recv),
                },
                "copy" => __recv.clone(),
                "pair" => {
                    let __bits = |__n: &str| match __field(__n) {
                        Some(Int(__v)) => __v,
                        _ => 0,
                    };
                    let __perm = |__v: i128| {
                        Object(
                            format!("<Permissions value={}>", __v),
                            "Permissions".to_string(),
                            vec![("value".to_string(), Int(__v))],
                            vec!["Permissions".to_string()],
                        )
                    };
                    Tuple(vec![
                        __perm(__bits("__xlate_allow")),
                        __perm(__bits("__xlate_deny")),
                    ])
                }
                "is_subset" | "is_superset" | "is_strict_subset" | "is_strict_superset" => {
                    let __mine = match __field("value") {
                        Some(Int(__v)) => __v,
                        _ => __no_attr(&__recv),
                    };
                    let __other = match __args.first() {
                        Some(Object(_, _, __of, _)) => {
                            match __of.iter().find(|(__k, _)| __k == "value") {
                                Some((_, Int(__v))) => *__v,
                                _ => {
                                    __xlate_raise("TypeError", "expected a flag object".to_string())
                                }
                            }
                        }
                        _ => __xlate_raise("TypeError", "expected a flag object".to_string()),
                    };
                    Bool(match __m {
                        "is_subset" => __mine & __other == __mine,
                        "is_superset" => __mine & __other == __other,
                        "is_strict_subset" => __mine & __other == __mine && __mine != __other,
                        _ => __mine & __other == __other && __mine != __other,
                    })
                }
                "is_empty" => {
                    let __bits = |__n: &str| match __field(__n) {
                        Some(Int(__v)) => __v,
                        _ => 0,
                    };
                    Bool(__bits("__xlate_allow") == 0 && __bits("__xlate_deny") == 0)
                }
                "get" | "keys" | "values" | "items" => {
                    // SimpleNamespace-style objects: delegate to
                    // the captured __dict__.
                    let __d = Dict(
                        __fields
                            .iter()
                            .filter(|(__k, _)| !__k.starts_with("__xlate_"))
                            .map(|(__k, __v)| (Str(__k.clone()), __v.clone()))
                            .collect(),
                    );
                    __xlate_py_method(__d, __m, __args)
                }
                _ => __no_attr(&__recv),
            }
        }
        _ => __no_attr(&__recv),
    }
}
fn __xlate_py_str_arg(__args: &[__XlatePyVal], __i: usize, __name: &str) -> String {
    match __args.get(__i) {
        Some(__XlatePyVal::Str(__s)) => __s.clone(),
        Some(__other) => __xlate_raise(
            "TypeError",
            format!(
                "{} arg must be str, not {}",
                __name,
                __xlate_py_type_name(__other)
            ),
        ),
        None => __xlate_raise(
            "TypeError",
            format!("{} expected at least {} argument(s)", __name, __i + 1),
        ),
    }
}
fn __xlate_py_str_method(__s: &str, __name: &str, __args: &[__XlatePyVal]) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __chars: Vec<char> = __s.chars().collect();
    match __name {
        "lower" => Str(__s.to_lowercase()),
        "upper" => Str(__s.to_uppercase()),
        "title" => {
            let mut __out = String::new();
            let mut __prev_alpha = false;
            for __c in __s.chars() {
                if __c.is_alphabetic() {
                    if __prev_alpha {
                        __out.extend(__c.to_lowercase());
                    } else {
                        __out.extend(__c.to_uppercase());
                    }
                    __prev_alpha = true;
                } else {
                    __out.push(__c);
                    __prev_alpha = false;
                }
            }
            Str(__out)
        }
        "capitalize" => {
            let mut __it = __s.chars();
            match __it.next() {
                None => Str(String::new()),
                Some(__first) => {
                    Str(__first.to_uppercase().collect::<String>() + &__it.as_str().to_lowercase())
                }
            }
        }
        "swapcase" => Str(__s
            .chars()
            .flat_map(|__c| {
                if __c.is_uppercase() {
                    __c.to_lowercase().collect::<Vec<_>>()
                } else {
                    __c.to_uppercase().collect::<Vec<_>>()
                }
            })
            .collect()),
        "strip" | "lstrip" | "rstrip" => {
            let __set: Option<Vec<char>> = match __args.first() {
                None | Some(Null) => None,
                Some(Str(__c)) => Some(__c.chars().collect()),
                Some(__other) => __xlate_raise(
                    "TypeError",
                    format!(
                        "strip arg must be str or None, not {}",
                        __xlate_py_type_name(__other)
                    ),
                ),
            };
            let __is_stripped = |__c: char| match &__set {
                None => __c.is_whitespace(),
                Some(__set) => __set.contains(&__c),
            };
            let __start = if __name == "rstrip" {
                0
            } else {
                __chars
                    .iter()
                    .position(|__c| !__is_stripped(*__c))
                    .unwrap_or(__chars.len())
            };
            let __end = if __name == "lstrip" {
                __chars.len()
            } else {
                __chars
                    .iter()
                    .rposition(|__c| !__is_stripped(*__c))
                    .map(|__i| __i + 1)
                    .unwrap_or(0)
            };
            if __start >= __end {
                Str(String::new())
            } else {
                Str(__chars[__start..__end].iter().collect())
            }
        }
        "split" | "rsplit" => {
            let __maxsplit = __args
                .get(1)
                .map(|__v| __xlate_py_to_int(__v))
                .unwrap_or(-1);
            match __args.first() {
                None | Some(Null) => {
                    // Whitespace split: runs of whitespace, no empties.
                    let mut __parts: Vec<String> = Vec::new();
                    let mut __cur = String::new();
                    let mut __splits = 0i128;
                    let mut __idx = 0usize;
                    let __total = __chars.len();
                    while __idx < __total {
                        if __maxsplit >= 0 && __splits >= __maxsplit {
                            // Remainder, stripped of leading whitespace
                            // only when a split already happened.
                            let __rest: String = __chars[__idx..].iter().collect();
                            let __rest = if __parts.is_empty() && __cur.is_empty() {
                                __rest.trim_start().to_string()
                            } else {
                                __rest
                            };
                            if !__rest.is_empty() || !__cur.is_empty() {
                                __parts.push(format!("{}{}", __cur, __rest));
                            }
                            __cur = String::new();
                            break;
                        }
                        let __c = __chars[__idx];
                        if __c.is_whitespace() {
                            if !__cur.is_empty() {
                                __parts.push(std::mem::take(&mut __cur));
                                __splits += 1;
                            }
                            __idx += 1;
                        } else {
                            __cur.push(__c);
                            __idx += 1;
                        }
                    }
                    if !__cur.is_empty() {
                        __parts.push(__cur);
                    }
                    if __name == "rsplit" && __maxsplit >= 0 {
                        // Recompute from the right for bounded rsplit.
                        let __all: Vec<String> =
                            __s.split_whitespace().map(|__p| __p.to_string()).collect();
                        if (__all.len() as i128) > __maxsplit {
                            let __cut = __all.len() - __maxsplit as usize;
                            let __head = __all[..__cut].join(" ");
                            // Head must be the original text up to the
                            // cut point; approximate with single spaces
                            // only when the original used them.  Exact
                            // reconstruction: find the byte offset.
                            let _ = __head;
                            let mut __seen = 0usize;
                            let mut __pos = __s.len();
                            let mut __in_word = false;
                            for (__bi, __c) in __s.char_indices().rev() {
                                if __c.is_whitespace() {
                                    if __in_word {
                                        __seen += 1;
                                        if __seen == __maxsplit as usize {
                                            __pos = __bi;
                                            break;
                                        }
                                        __in_word = false;
                                    }
                                } else {
                                    __in_word = true;
                                }
                            }
                            let mut __out = vec![__s[..__pos].trim_end().to_string()];
                            __out.extend(__all[__cut..].iter().cloned());
                            return List(__out.into_iter().map(Str).collect());
                        }
                        return List(__all.into_iter().map(Str).collect());
                    }
                    List(__parts.into_iter().map(Str).collect())
                }
                Some(Str(__sep)) => {
                    if __sep.is_empty() {
                        __xlate_raise("ValueError", "empty separator".to_string());
                    }
                    let __parts: Vec<String> = if __maxsplit < 0 {
                        __s.split(__sep.as_str())
                            .map(|__p| __p.to_string())
                            .collect()
                    } else if __name == "split" {
                        __s.splitn(__maxsplit as usize + 1, __sep.as_str())
                            .map(|__p| __p.to_string())
                            .collect()
                    } else {
                        let mut __rev: Vec<String> = __s
                            .rsplitn(__maxsplit as usize + 1, __sep.as_str())
                            .map(|__p| __p.to_string())
                            .collect();
                        __rev.reverse();
                        __rev
                    };
                    List(__parts.into_iter().map(Str).collect())
                }
                Some(__other) => __xlate_raise(
                    "TypeError",
                    format!("must be str or None, not {}", __xlate_py_type_name(__other)),
                ),
            }
        }
        "splitlines" => {
            let __keep = __args.first().is_some_and(__xlate_py_truthy);
            let mut __out: Vec<__XlatePyVal> = Vec::new();
            let mut __cur = String::new();
            let mut __it = __s.chars().peekable();
            while let Some(__c) = __it.next() {
                if __c == '\n' || __c == '\r' {
                    if __c == '\r' && __it.peek() == Some(&'\n') {
                        __it.next();
                        if __keep {
                            __cur.push_str("\r\n");
                        }
                    } else if __keep {
                        __cur.push(__c);
                    }
                    __out.push(Str(std::mem::take(&mut __cur)));
                } else {
                    __cur.push(__c);
                }
            }
            if !__cur.is_empty() {
                __out.push(Str(__cur));
            }
            List(__out)
        }
        "join" => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __parts: Vec<String> = Vec::new();
            for (__i, __item) in __items.iter().enumerate() {
                match __item {
                    Str(__p) => __parts.push(__p.clone()),
                    __other => __xlate_raise(
                        "TypeError",
                        format!(
                            "sequence item {}: expected str instance, {} found",
                            __i,
                            __xlate_py_type_name(__other)
                        ),
                    ),
                }
            }
            Str(__parts.join(__s))
        }
        "replace" => {
            let __old = __xlate_py_str_arg(__args, 0, "replace");
            let __new = __xlate_py_str_arg(__args, 1, "replace");
            let __count = __args
                .get(2)
                .map(|__v| __xlate_py_to_int(__v))
                .unwrap_or(-1);
            if __count < 0 {
                Str(__s.replace(&__old, &__new))
            } else {
                Str(__s.replacen(&__old, &__new, __count as usize))
            }
        }
        "startswith" | "endswith" => {
            let __prefixes: Vec<String> = match __args.first() {
                Some(Str(__p)) => vec![__p.clone()],
                Some(Tuple(__xs)) => __xs
                    .iter()
                    .map(|__x| match __x {
                        Str(__p) => __p.clone(),
                        __other => __xlate_raise(
                            "TypeError",
                            format!(
                                "tuple for {} must only contain str, not {}",
                                __name,
                                __xlate_py_type_name(__other)
                            ),
                        ),
                    })
                    .collect(),
                Some(__other) => __xlate_raise(
                    "TypeError",
                    format!(
                        "{} first arg must be str or a tuple of str, not {}",
                        __name,
                        __xlate_py_type_name(__other)
                    ),
                ),
                None => __xlate_raise(
                    "TypeError",
                    format!("{} expected at least 1 argument", __name),
                ),
            };
            // Optional start/end bounds.
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v));
            let __end = __args.get(2).map(|__v| __xlate_py_to_int(__v));
            let __len = __chars.len() as i128;
            let __lo = match __start {
                None => 0,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hi = match __end {
                None => __len,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __sub: String = if __lo >= __hi {
                String::new()
            } else {
                __chars[__lo as usize..__hi as usize].iter().collect()
            };
            Bool(__prefixes.iter().any(|__p| {
                if __name == "startswith" {
                    __sub.starts_with(__p.as_str())
                } else {
                    __sub.ends_with(__p.as_str())
                }
            }))
        }
        "find" | "rfind" | "index" | "rindex" | "count" => {
            let __sub = __xlate_py_str_arg(__args, 0, __name);
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v));
            let __end = __args.get(2).map(|__v| __xlate_py_to_int(__v));
            let __len = __chars.len() as i128;
            let __lo = match __start {
                None => 0,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hi = match __end {
                None => __len,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hay: String = if __lo >= __hi {
                String::new()
            } else {
                __chars[__lo as usize..__hi as usize].iter().collect()
            };
            let __char_pos =
                |__byte_pos: usize| -> i128 { __lo + __hay[..__byte_pos].chars().count() as i128 };
            match __name {
                "count" => {
                    if __sub.is_empty() {
                        Int(__hay.chars().count() as i128 + 1)
                    } else {
                        Int(__hay.matches(&__sub).count() as i128)
                    }
                }
                "find" => Int(__hay.find(&__sub).map(__char_pos).unwrap_or(-1)),
                "rfind" => Int(__hay.rfind(&__sub).map(__char_pos).unwrap_or(-1)),
                "index" => match __hay.find(&__sub) {
                    Some(__p) => Int(__char_pos(__p)),
                    None => __xlate_raise("ValueError", "substring not found".to_string()),
                },
                _ => match __hay.rfind(&__sub) {
                    Some(__p) => Int(__char_pos(__p)),
                    None => __xlate_raise("ValueError", "substring not found".to_string()),
                },
            }
        }
        "isdigit" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_numeric())),
        "isdecimal" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_ascii_digit())),
        "isalpha" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_alphabetic())),
        "isalnum" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_alphanumeric())),
        "isspace" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_whitespace())),
        "isupper" => Bool(
            __s.chars().any(|__c| __c.is_alphabetic())
                && !__s.chars().any(|__c| __c.is_lowercase()),
        ),
        "islower" => Bool(
            __s.chars().any(|__c| __c.is_alphabetic())
                && !__s.chars().any(|__c| __c.is_uppercase()),
        ),
        "istitle" => {
            let mut __prev_alpha = false;
            let mut __any = false;
            for __c in __s.chars() {
                if __c.is_alphabetic() {
                    __any = true;
                    if __prev_alpha && __c.is_uppercase() {
                        return Bool(false);
                    }
                    if !__prev_alpha && __c.is_lowercase() {
                        return Bool(false);
                    }
                    __prev_alpha = true;
                } else {
                    __prev_alpha = false;
                }
            }
            Bool(__any)
        }
        "isidentifier" => {
            let mut __it = __s.chars();
            match __it.next() {
                None => Bool(false),
                Some(__first) => Bool(
                    (__first.is_alphabetic() || __first == '_')
                        && __it.all(|__c| __c.is_alphanumeric() || __c == '_'),
                ),
            }
        }
        "zfill" => {
            let __width = __xlate_py_to_int(&__args[0]);
            let __len = __chars.len() as i128;
            if __width <= __len {
                Str(__s.to_string())
            } else {
                let __pad = (__width - __len) as usize;
                if __s.starts_with(['+', '-']) {
                    Str(format!("{}{}{}", &__s[..1], "0".repeat(__pad), &__s[1..]))
                } else {
                    Str(format!("{}{}", "0".repeat(__pad), __s))
                }
            }
        }
        "ljust" | "rjust" | "center" => {
            let __width = __xlate_py_to_int(&__args[0]);
            let __fill = match __args.get(1) {
                None => ' ',
                Some(Str(__f)) if __f.chars().count() == 1 => __f.chars().next().unwrap(),
                _ => __xlate_raise(
                    "TypeError",
                    "The fill character must be exactly one character long".to_string(),
                ),
            };
            let __len = __chars.len() as i128;
            if __width <= __len {
                Str(__s.to_string())
            } else {
                let __pad = (__width - __len) as usize;
                match __name {
                    "ljust" => Str(format!("{}{}", __s, __fill.to_string().repeat(__pad))),
                    "rjust" => Str(format!("{}{}", __fill.to_string().repeat(__pad), __s)),
                    _ => {
                        let __left = __pad / 2 + (__pad & __width as usize & 1);
                        let __right = __pad - __left;
                        Str(format!(
                            "{}{}{}",
                            __fill.to_string().repeat(__left),
                            __s,
                            __fill.to_string().repeat(__right)
                        ))
                    }
                }
            }
        }
        "encode" => {
            let __enc = match __args.first() {
                None => "utf-8".to_string(),
                Some(Str(__e)) => __e.to_lowercase().replace('_', "-"),
                Some(__other) => __xlate_raise(
                    "TypeError",
                    format!(
                        "encode() argument 1 must be str, not {}",
                        __xlate_py_type_name(__other)
                    ),
                ),
            };
            match __enc.as_str() {
                "utf-8" | "utf8" => Bytes(__s.as_bytes().to_vec()),
                "ascii" | "us-ascii" => {
                    if __s.is_ascii() {
                        Bytes(__s.as_bytes().to_vec())
                    } else {
                        __xlate_raise("UnicodeEncodeError", "'ascii' codec can't encode characters in position 0: ordinal not in range(128)".to_string())
                    }
                }
                _ => __xlate_raise("LookupError", format!("unknown encoding: {}", __enc)),
            }
        }
        "format" => {
            // str.format with positional {} / {0} and attribute /
            // index access is not modelled here; the converter
            // does not emit this method.
            __xlate_raise(
                "AttributeError",
                "'str' object has no attribute 'format'".to_string(),
            )
        }
        _ => __xlate_raise(
            "AttributeError",
            format!("'str' object has no attribute '{}'", __name),
        ),
    }
}
fn __xlate_py_bytes_method(__b: &[u8], __name: &str, __args: &[__XlatePyVal]) -> __XlatePyVal {
    use __XlatePyVal::*;
    match __name {
        "decode" => {
            let __enc = match __args.first() {
                None => "utf-8".to_string(),
                Some(Str(__e)) => __e.to_lowercase().replace('_', "-"),
                Some(__other) => __xlate_raise(
                    "TypeError",
                    format!(
                        "decode() argument 1 must be str, not {}",
                        __xlate_py_type_name(__other)
                    ),
                ),
            };
            let __errors = match __args.get(1) {
                None => "strict".to_string(),
                Some(Str(__e)) => __e.clone(),
                _ => "strict".to_string(),
            };
            match __enc.as_str() {
                "utf-8" | "utf8" => match __errors.as_str() {
                    "replace" => Str(String::from_utf8_lossy(__b).to_string()),
                    "ignore" => Str(String::from_utf8_lossy(__b).replace('\u{fffd}', "")),
                    _ => match std::str::from_utf8(__b) {
                        Ok(__s) => Str(__s.to_string()),
                        Err(__e) => __xlate_raise(
                            "UnicodeDecodeError",
                            format!("'utf-8' codec can't decode byte 0x{:02x} in position {}: invalid start byte", __b[__e.valid_up_to()], __e.valid_up_to()),
                        ),
                    },
                },
                "ascii" | "us-ascii" => {
                    if __b.is_ascii() {
                        Str(String::from_utf8_lossy(__b).to_string())
                    } else if __errors == "replace" {
                        Str(__b.iter().map(|__c| if *__c < 128 { *__c as char } else { '\u{fffd}' }).collect())
                    } else if __errors == "ignore" {
                        Str(__b.iter().filter(|__c| **__c < 128).map(|__c| *__c as char).collect())
                    } else {
                        __xlate_raise("UnicodeDecodeError", "'ascii' codec can't decode byte in position 0: ordinal not in range(128)".to_string())
                    }
                }
                "latin-1" | "latin1" | "iso-8859-1" => {
                    Str(__b.iter().map(|__c| *__c as char).collect())
                }
                _ => __xlate_raise("LookupError", format!("unknown encoding: {}", __enc)),
            }
        }
        "hex" => Str(__b.iter().map(|__c| format!("{:02x}", __c)).collect()),
        "startswith" | "endswith" => {
            let __prefixes: Vec<Vec<u8>> = match __args.first() {
                Some(Bytes(__p)) => vec![__p.clone()],
                Some(Tuple(__xs)) => __xs
                    .iter()
                    .map(|__x| match __x {
                        Bytes(__p) => __p.clone(),
                        __other => __xlate_raise(
                            "TypeError",
                            format!(
                                "tuple for {} must only contain bytes, not {}",
                                __name,
                                __xlate_py_type_name(__other)
                            ),
                        ),
                    })
                    .collect(),
                _ => __xlate_raise(
                    "TypeError",
                    format!("{} first arg must be bytes or a tuple of bytes", __name),
                ),
            };
            Bool(__prefixes.iter().any(|__p| {
                if __name == "startswith" {
                    __b.starts_with(__p.as_slice())
                } else {
                    __b.ends_with(__p.as_slice())
                }
            }))
        }
        "strip" | "lstrip" | "rstrip" => {
            let __set: Option<Vec<u8>> = match __args.first() {
                None | Some(Null) => None,
                Some(Bytes(__c)) => Some(__c.clone()),
                _ => __xlate_raise("TypeError", "strip arg must be bytes or None".to_string()),
            };
            let __is_stripped = |__c: u8| match &__set {
                None => __c.is_ascii_whitespace(),
                Some(__set) => __set.contains(&__c),
            };
            let __start = if __name == "rstrip" {
                0
            } else {
                __b.iter()
                    .position(|__c| !__is_stripped(*__c))
                    .unwrap_or(__b.len())
            };
            let __end = if __name == "lstrip" {
                __b.len()
            } else {
                __b.iter()
                    .rposition(|__c| !__is_stripped(*__c))
                    .map(|__i| __i + 1)
                    .unwrap_or(0)
            };
            if __start >= __end {
                Bytes(Vec::new())
            } else {
                Bytes(__b[__start..__end].to_vec())
            }
        }
        "lower" => Bytes(__b.to_ascii_lowercase()),
        "upper" => Bytes(__b.to_ascii_uppercase()),
        "split" | "rsplit" => {
            let __maxsplit = __args
                .get(1)
                .map(|__v| __xlate_py_to_int(__v))
                .unwrap_or(-1);
            match __args.first() {
                None | Some(Null) => {
                    let __parts: Vec<__XlatePyVal> = __b
                        .split(|__c| __c.is_ascii_whitespace())
                        .filter(|__p| !__p.is_empty())
                        .map(|__p| Bytes(__p.to_vec()))
                        .collect();
                    List(__parts)
                }
                Some(Bytes(__sep)) => {
                    if __sep.is_empty() {
                        __xlate_raise("ValueError", "empty separator".to_string());
                    }
                    let mut __parts: Vec<Vec<u8>> = Vec::new();
                    let mut __rest: &[u8] = __b;
                    let mut __splits = 0i128;
                    if __name == "split" {
                        loop {
                            if __maxsplit >= 0 && __splits >= __maxsplit {
                                break;
                            }
                            match __rest
                                .windows(__sep.len())
                                .position(|__w| __w == __sep.as_slice())
                            {
                                Some(__pos) => {
                                    __parts.push(__rest[..__pos].to_vec());
                                    __rest = &__rest[__pos + __sep.len()..];
                                    __splits += 1;
                                }
                                None => break,
                            }
                        }
                        __parts.push(__rest.to_vec());
                    } else {
                        let mut __rev: Vec<Vec<u8>> = Vec::new();
                        loop {
                            if __maxsplit >= 0 && __splits >= __maxsplit {
                                break;
                            }
                            match __rest
                                .windows(__sep.len())
                                .rposition(|__w| __w == __sep.as_slice())
                            {
                                Some(__pos) => {
                                    __rev.push(__rest[__pos + __sep.len()..].to_vec());
                                    __rest = &__rest[..__pos];
                                    __splits += 1;
                                }
                                None => break,
                            }
                        }
                        __rev.push(__rest.to_vec());
                        __rev.reverse();
                        __parts = __rev;
                    }
                    List(__parts.into_iter().map(Bytes).collect())
                }
                _ => __xlate_raise("TypeError", "must be bytes or None".to_string()),
            }
        }
        "join" => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __out: Vec<u8> = Vec::new();
            for (__i, __item) in __items.iter().enumerate() {
                if __i > 0 {
                    __out.extend_from_slice(__b);
                }
                match __item {
                    Bytes(__p) => __out.extend_from_slice(__p),
                    __other => __xlate_raise(
                        "TypeError",
                        format!(
                            "sequence item {}: expected a bytes-like object, {} found",
                            __i,
                            __xlate_py_type_name(__other)
                        ),
                    ),
                }
            }
            Bytes(__out)
        }
        "replace" => {
            let __old = match __args.first() {
                Some(Bytes(__v)) => __v.clone(),
                _ => __xlate_raise("TypeError", "replace arg must be bytes".to_string()),
            };
            let __new = match __args.get(1) {
                Some(Bytes(__v)) => __v.clone(),
                _ => __xlate_raise("TypeError", "replace arg must be bytes".to_string()),
            };
            let __count = __args
                .get(2)
                .map(|__v| __xlate_py_to_int(__v))
                .unwrap_or(-1);
            let mut __out: Vec<u8> = Vec::new();
            let mut __rest: &[u8] = __b;
            let mut __done = 0i128;
            if __old.is_empty() {
                // CPython inserts between every byte.
                let mut __positions = __b.len() + 1;
                if __count >= 0 {
                    __positions = __positions.min(__count as usize);
                }
                for __i in 0..__positions {
                    __out.extend_from_slice(&__new);
                    if __i < __b.len() {
                        __out.push(__b[__i]);
                    }
                }
                if __count >= 0 && (__count as usize) < __b.len() + 1 {
                    __out.extend_from_slice(&__b[__count as usize..]);
                }
                return Bytes(__out);
            }
            loop {
                if __count >= 0 && __done >= __count {
                    break;
                }
                match __rest
                    .windows(__old.len())
                    .position(|__w| __w == __old.as_slice())
                {
                    Some(__pos) => {
                        __out.extend_from_slice(&__rest[..__pos]);
                        __out.extend_from_slice(&__new);
                        __rest = &__rest[__pos + __old.len()..];
                        __done += 1;
                    }
                    None => break,
                }
            }
            __out.extend_from_slice(__rest);
            Bytes(__out)
        }
        "find" | "rfind" | "index" | "rindex" | "count" => {
            let __sub = match __args.first() {
                Some(Bytes(__v)) => __v.clone(),
                Some(__other) => match __xlate_py_int_val(__other) {
                    Some(__n) if (0..=255).contains(&__n) => vec![__n as u8],
                    _ => __xlate_raise(
                        "TypeError",
                        "argument should be bytes-like or int".to_string(),
                    ),
                },
                None => __xlate_raise(
                    "TypeError",
                    format!("{} expected at least 1 argument", __name),
                ),
            };
            if __sub.is_empty() {
                return Int(match __name {
                    "count" => __b.len() as i128 + 1,
                    "rfind" | "rindex" => __b.len() as i128,
                    _ => 0,
                });
            }
            let __positions: Vec<usize> = __b
                .windows(__sub.len())
                .enumerate()
                .filter(|(_, __w)| *__w == __sub.as_slice())
                .map(|(__i, _)| __i)
                .collect();
            match __name {
                "count" => {
                    // Non-overlapping count.
                    let mut __n = 0i128;
                    let mut __next = 0usize;
                    for __p in __positions {
                        if __p >= __next {
                            __n += 1;
                            __next = __p + __sub.len();
                        }
                    }
                    Int(__n)
                }
                "find" => Int(__positions.first().map(|__p| *__p as i128).unwrap_or(-1)),
                "rfind" => Int(__positions.last().map(|__p| *__p as i128).unwrap_or(-1)),
                "index" => match __positions.first() {
                    Some(__p) => Int(*__p as i128),
                    None => __xlate_raise("ValueError", "subsection not found".to_string()),
                },
                _ => match __positions.last() {
                    Some(__p) => Int(*__p as i128),
                    None => __xlate_raise("ValueError", "subsection not found".to_string()),
                },
            }
        }
        _ => __xlate_raise(
            "AttributeError",
            format!("'bytes' object has no attribute '{}'", __name),
        ),
    }
}

// import io (mapped)

// import os (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import types (SimpleNamespace mapped)

// import unittest (mapped)

// from unittest import mock (mapped)

// PIL import (subset mapped)

// project import `core.general.omikuji` resolved via crate::

// project import `core.general.omikuji` resolved via crate::

pub use crate::core::general::omikuji::store::OmikujiStore;

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FixedRoll {
    pub roll: Option<Value>,
}
impl _FixedRoll {
    pub fn __xlate_placeholder() -> Self {
        Self { roll: None }
    }
    pub fn new(roll: Value) -> Self {
        let mut __this = Self { roll: None };
        __this.roll = Some(roll);
        __this
    }
    pub fn randint<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `randint` has unannotated parameter `a`")
    }
}

pub struct RankWeightsTest {
    pub __base: __XlateTestCase,
}
impl RankWeightsTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_weights_sum_to_100" => __xlate_catch(|| {
                            self.test_weights_sum_to_100();
                        }),
                        "test_rank_boundaries" => __xlate_catch(|| {
                            self.test_rank_boundaries();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_weights_sum_to_100(&mut self) {
        __xlate_assert_eq(
            __xlate_py_builtin(
                "sum",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_RANK_WEIGHTS())
                        .iter()
                        .map(|__pyv_2| __XlatePyVal::Int((*(__pyv_2)) as i128))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_RANKS())
                        .iter()
                        .map(|__pyv_5| __XlatePyVal::Str((__pyv_5).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((12) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_RANK_WEIGHTS())
                        .iter()
                        .map(|__pyv_8| __XlatePyVal::Int((*(__pyv_8)) as i128))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((12) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (12, "大吉".to_string()),
            (13, "中吉".to_string()),
            (30, "中吉".to_string()),
            (31, "小吉".to_string()),
            (46, "小吉".to_string()),
            (47, "吉".to_string()),
            (66, "吉".to_string()),
            (67, "半吉".to_string()),
            (72, "半吉".to_string()),
            (73, "末吉".to_string()),
            (81, "末吉".to_string()),
            (82, "末小吉".to_string()),
            (84, "末小吉".to_string()),
            (85, "凶".to_string()),
            (92, "凶".to_string()),
            (93, "小凶".to_string()),
            (95, "小凶".to_string()),
            (96, "半凶".to_string()),
            (97, "半凶".to_string()),
            (98, "末凶".to_string()),
            (99, "末凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_10 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_9 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "normal".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_9 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_10, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
}

pub struct PoolCoverageTest {
    pub __base: __XlateTestCase,
}
impl PoolCoverageTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_all_ranks_have_full_pools" => __xlate_catch(|| {
                            self.test_all_ranks_have_full_pools();
                        }),
                        "test_text_lengths_fit_the_slip_layout" => __xlate_catch(|| {
                            self.test_text_lengths_fit_the_slip_layout();
                        }),
                        "test_bad_ranks_have_no_contradictory_texts" => __xlate_catch(|| {
                            self.test_bad_ranks_have_no_contradictory_texts();
                        }),
                        "test_daikichi_has_no_negative_texts" => __xlate_catch(|| {
                            self.test_daikichi_has_no_negative_texts();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_all_ranks_have_full_pools(&mut self) {
        for rank in crate::core::general::omikuji::fortunes::__data_RANKS() {
            let __ut_label_12 = vec![format!(
                "rank={}",
                __xlate_py_repr(&__XlatePyVal::Str((rank).to_string()))
            )]
            .join(", ");
            let __ut_res_11 = __xlate_catch(|| {
                __xlate_assert_cmp(
                    __xlate_py_builtin(
                        "len",
                        vec![__XlatePyVal::List(
                            ((crate::core::general::omikuji::fortunes::__data_WAKA())
                                .get(&rank)
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                                .clone())
                            .iter()
                            .map(|__pyv_17| {
                                let __pyt_18 = (__pyv_17);
                                __XlatePyVal::Tuple(vec![
                                    __XlatePyVal::Str((&__pyt_18.0).to_string()),
                                    __XlatePyVal::Str((&__pyt_18.1).to_string()),
                                ])
                            })
                            .collect(),
                        )],
                    ),
                    __XlatePyVal::Int((3) as i128),
                    "greater_equal",
                    self.__base.long_message,
                    None,
                );
                __xlate_assert_cmp(
                    __xlate_py_builtin(
                        "len",
                        vec![__XlatePyVal::List(
                            ((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                                .get(&rank)
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                                .clone())
                            .iter()
                            .map(|__pyv_22| __XlatePyVal::Str((__pyv_22).to_string()))
                            .collect(),
                        )],
                    ),
                    __XlatePyVal::Int((3) as i128),
                    "greater_equal",
                    self.__base.long_message,
                    None,
                );
                let mut pools = (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
                    .get(&rank)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                    .clone();
                __xlate_assert_eq(
                    __xlate_py_set_of(__XlatePyVal::Dict(
                        (pools)
                            .iter()
                            .map(|(__pyk_29, __pyv_30)| {
                                (
                                    __XlatePyVal::Str((__pyk_29).to_string()),
                                    __XlatePyVal::List(
                                        (__pyv_30)
                                            .iter()
                                            .map(|__pyv_31| {
                                                __XlatePyVal::Str((__pyv_31).to_string())
                                            })
                                            .collect(),
                                    ),
                                )
                            })
                            .collect(),
                    )),
                    __xlate_py_set_of(__XlatePyVal::List(
                        (crate::core::general::omikuji::fortunes::__data_ITEMS())
                            .iter()
                            .map(|__pyv_34| __XlatePyVal::Str((__pyv_34).to_string()))
                            .collect(),
                    )),
                    self.__base.long_message,
                    None,
                );
                for name in crate::core::general::omikuji::fortunes::__data_ITEMS() {
                    __xlate_assert_cmp(
                        __xlate_py_builtin(
                            "len",
                            vec![__XlatePyVal::List(
                                ((pools)
                                    .get(&name)
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("{:?}", name))
                                    })
                                    .clone())
                                .iter()
                                .map(|__pyv_38| __XlatePyVal::Str((__pyv_38).to_string()))
                                .collect(),
                            )],
                        ),
                        __XlatePyVal::Int((3) as i128),
                        "greater_equal",
                        self.__base.long_message,
                        None,
                    );
                }
            });
            if let Err((__kind, __msg)) = __ut_res_11 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_12, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_text_lengths_fit_the_slip_layout(&mut self) {
        for rank in crate::core::general::omikuji::fortunes::__data_RANKS() {
            for (name, texts) in (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
                .iter()
            {
                for text in texts {
                    __xlate_assert_cmp(
                        __xlate_py_builtin("len", vec![__XlatePyVal::Str((text).to_string())]),
                        __XlatePyVal::Int((15) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                }
            }
            for (kami, shimo) in (crate::core::general::omikuji::fortunes::__data_WAKA())
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
            {
                for part in {
                    let __t = ((kami, shimo));
                    vec![__t.0.clone(), __t.1.clone()].into_iter()
                } {
                    let mut visible = part.replace(" ", "").replace("　", "");
                    __xlate_assert_cmp(
                        __xlate_py_builtin("len", vec![__XlatePyVal::Str((visible).to_string())]),
                        __XlatePyVal::Int((16) as i128),
                        "less_equal",
                        self.__base.long_message,
                        Some(format!("{}", (rank, part))),
                    );
                }
            }
            for summary in (crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
            {
                __xlate_assert_cmp(
                    __xlate_py_builtin("len", vec![__XlatePyVal::Str((summary).to_string())]),
                    __XlatePyVal::Int((45) as i128),
                    "less_equal",
                    self.__base.long_message,
                    Some(format!("{}", (rank, summary))),
                );
            }
        }
    }
    pub fn test_bad_ranks_have_no_contradictory_texts(&mut self) {
        let mut bad_ranks = (
            "凶".to_string(),
            "小凶".to_string(),
            "半凶".to_string(),
            "末凶".to_string(),
            "大凶".to_string(),
        );
        for rank in {
            let __t = (bad_ranks);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            for (name, texts) in (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone()
                .iter()
            {
                for text in texts {
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("絶好").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("大いに良し").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                    __xlate_assert_not_in(
                        __XlatePyVal::Str(("大いに利").to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (rank, name, text))),
                    );
                }
            }
            __xlate_assert_not_in(__XlatePyVal::Str(("叶う").to_string()), __xlate_py_method(__xlate_py_method(__xlate_py_subscript(__xlate_py_method(__xlate_py_subscript(__XlatePyVal::List((((crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES()).get(&rank).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank))).clone()).get("願望").unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "願望"))).clone()).iter().map(|__pyv_64| __XlatePyVal::Str((__pyv_64).to_string())).collect()), __XlatePyVal::Int(((0)) as i128)), "split", vec![__XlatePyVal::Str(("。").to_string())]), __XlatePyVal::Int(((0)) as i128)), "replace", vec![__XlatePyVal::Str(("叶わない").to_string()), __XlatePyVal::Str(("").to_string())]), "replace", vec![__XlatePyVal::Str(("叶い難い").to_string()), __XlatePyVal::Str(("").to_string())]), self.__base.long_message, Some(format!("{}", (rank, "願望".to_string()))));
        }
    }
    pub fn test_daikichi_has_no_negative_texts(&mut self) {
        let mut negatives = (
            "叶わない".to_string(),
            "来ない".to_string(),
            "出ない".to_string(),
            "控えよ".to_string(),
            "諦め".to_string(),
        );
        for (name, texts) in (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
            .get("大吉")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大吉")))
            .clone()
            .iter()
        {
            for text in texts {
                for word in {
                    let __t = (negatives);
                    vec![
                        __t.0.clone(),
                        __t.1.clone(),
                        __t.2.clone(),
                        __t.3.clone(),
                        __t.4.clone(),
                    ]
                    .into_iter()
                } {
                    __xlate_assert_not_in(
                        __XlatePyVal::Str((word).to_string()),
                        __XlatePyVal::Str((text).to_string()),
                        self.__base.long_message,
                        Some(format!("{}", (name, text))),
                    );
                }
            }
        }
    }
}

pub struct DailyFixTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub store: crate::core::general::omikuji::store::OmikujiStore,
}
impl DailyFixTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            store: OmikujiStore::__xlate_placeholder(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            store: OmikujiStore::__xlate_placeholder(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "test_same_day_same_result" => __xlate_catch(|| {
                            self.test_same_day_same_result();
                        }),
                        "test_next_day_redraws" => __xlate_catch(|| {
                            self.test_next_day_redraws();
                        }),
                        "test_users_are_independent" => __xlate_catch(|| {
                            self.test_users_are_independent();
                        }),
                        "test_seeded_draw_is_deterministic" => __xlate_catch(|| {
                            self.test_seeded_draw_is_deterministic();
                        }),
                        "test_store_survives_reload" => __xlate_catch(|| {
                            self.test_store_survives_reload();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.store = OmikujiStore::new(
            serde_json::to_value(
                &(std::path::PathBuf::from(&self._tmp.name())
                    .join(&"omikuji.json")
                    .to_string_lossy()
                    .into_owned()),
            )
            .unwrap(),
        );
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_same_day_same_result(&mut self) {
        let (mut first, mut created1) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created2) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created1)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((created2)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            {
                let __pyo_69 = &(first);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_69),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_69.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_69.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_70 = (&__pyo_69.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_70.0).to_string()),
                                __XlatePyVal::Str((&__pyt_70.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_69.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_69.items)
                                    .iter()
                                    .map(|__pyv_71| {
                                        let __pyt_72 = (__pyv_71);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_72.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_72.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_69.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            {
                let __pyo_77 = &(second);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_77),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_77.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_77.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_78 = (&__pyo_77.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_78.0).to_string()),
                                __XlatePyVal::Str((&__pyt_78.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_77.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_77.items)
                                    .iter()
                                    .map(|__pyv_79| {
                                        let __pyt_80 = (__pyv_79);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_80.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_80.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_77.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            self.__base.long_message,
            None,
        );
    }
    pub fn test_next_day_redraws(&mut self) {
        let (mut _first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut _second, mut created) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-10".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_users_are_independent(&mut self) {
        let (mut _a, mut created_a) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut _b, mut created_b) =
            self.store
                .get_or_draw(111, 333, Some("2026-11-09".to_string()));
        let (mut _c, mut created_c) =
            self.store
                .get_or_draw(999, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            {
                let __pyb_82 = __XlatePyVal::Bool((created_a));
                if __xlate_py_truthy(&__pyb_82) {
                    {
                        let __pyb_81 = __XlatePyVal::Bool((created_b));
                        if __xlate_py_truthy(&__pyb_81) {
                            __XlatePyVal::Bool((created_c))
                        } else {
                            __pyb_81
                        }
                    }
                } else {
                    __pyb_82
                }
            },
            self.__base.long_message,
            None,
        );
    }
    pub fn test_seeded_draw_is_deterministic(&mut self) {
        let mut a = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        let mut b = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        __xlate_assert_eq(
            {
                let __pyo_87 = &(a);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_87),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_87.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_87.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_88 = (&__pyo_87.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_88.0).to_string()),
                                __XlatePyVal::Str((&__pyt_88.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_87.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_87.items)
                                    .iter()
                                    .map(|__pyv_89| {
                                        let __pyt_90 = (__pyv_89);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_90.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_90.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_87.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            {
                let __pyo_95 = &(b);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_95),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_95.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_95.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_96 = (&__pyo_95.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_96.0).to_string()),
                                __XlatePyVal::Str((&__pyt_96.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_95.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_95.items)
                                    .iter()
                                    .map(|__pyv_97| {
                                        let __pyt_98 = (__pyv_97);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_98.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_98.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_95.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str((a.rank).to_string()),
            __XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_RANKS())
                    .iter()
                    .map(|__pyv_100| __XlatePyVal::Str((__pyv_100).to_string()))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool({
                let __pyc_101 = __XlatePyVal::Int((1) as i128);
                let __pyc_102 = __XlatePyVal::Int((a.number) as i128);
                __xlate_py_compare("<=", &__pyc_101, &__pyc_102) && {
                    let __pyc_103 = __XlatePyVal::Int((100) as i128);
                    __xlate_py_compare("<=", &__pyc_102, &__pyc_103)
                }
            }),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (a.items
                    .iter()
                    .filter_map(|__comp_item| {
                        let (name, _) = __comp_item.clone();
                        Some(name)
                    })
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_105| __XlatePyVal::Str((__pyv_105).to_string()))
                .collect(),
            ),
            __xlate_py_list_of(__XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_ITEMS())
                    .iter()
                    .map(|__pyv_108| __XlatePyVal::Str((__pyv_108).to_string()))
                    .collect(),
            )),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_store_survives_reload(&mut self) {
        let (mut first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let mut reloaded = OmikujiStore::new(
            serde_json::to_value(
                &(std::path::PathBuf::from(&self._tmp.name())
                    .join(&"omikuji.json")
                    .to_string_lossy()
                    .into_owned()),
            )
            .unwrap(),
        );
        let (mut second, mut created) =
            reloaded.get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            {
                let __pyo_113 = &(first);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_113),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_113.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_113.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_114 = (&__pyo_113.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_114.0).to_string()),
                                __XlatePyVal::Str((&__pyt_114.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_113.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_113.items)
                                    .iter()
                                    .map(|__pyv_115| {
                                        let __pyt_116 = (__pyv_115);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_116.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_116.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_113.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            {
                let __pyo_121 = &(second);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_121),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_121.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_121.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_122 = (&__pyo_121.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_122.0).to_string()),
                                __XlatePyVal::Str((&__pyt_122.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_121.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_121.items)
                                    .iter()
                                    .map(|__pyv_123| {
                                        let __pyt_124 = (__pyv_123);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_124.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_124.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_121.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            self.__base.long_message,
            None,
        );
    }
}

pub struct UnlimitedUserTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub path: String,
    pub store: crate::core::general::omikuji::store::OmikujiStore,
}
impl UnlimitedUserTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: OmikujiStore::__xlate_placeholder(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: OmikujiStore::__xlate_placeholder(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "test_exempt_id_is_registered" => __xlate_catch(|| {
                            self.test_exempt_id_is_registered();
                        }),
                        "test_exempt_user_is_never_fixed_within_a_day" => __xlate_catch(|| {
                            self.test_exempt_user_is_never_fixed_within_a_day();
                        }),
                        "test_exempt_draws_vary" => __xlate_catch(|| {
                            self.test_exempt_draws_vary();
                        }),
                        "test_normal_user_stays_fixed_in_same_store" => __xlate_catch(|| {
                            self.test_normal_user_stays_fixed_in_same_store();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.path = std::path::PathBuf::from(&self._tmp.name())
            .join(&"omikuji.json")
            .to_string_lossy()
            .into_owned();
        self.store = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_exempt_id_is_registered(&mut self) {
        use crate::core::general::omikuji::store::is_unlimited_user;
        __xlate_assert_in(
            __XlatePyVal::Int((UnlimitedUserTest::EXEMPT_ID) as i128),
            __XlatePyVal::Set(
                (crate::core::general::omikuji::store::__data_UNLIMITED_USER_IDS())
                    .iter()
                    .map(|__pyv_126| __XlatePyVal::Int((*(__pyv_126)) as i128))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((is_unlimited_user(UnlimitedUserTest::EXEMPT_ID))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((is_unlimited_user(222))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_exempt_user_is_never_fixed_within_a_day(&mut self) {
        for _ in 0..3 {
            let (mut _fortune, mut created) = self.store.get_or_draw(
                111,
                UnlimitedUserTest::EXEMPT_ID,
                Some("2026-11-09".to_string()),
            );
            __xlate_assert_true(
                __XlatePyVal::Bool((created)),
                self.__base.long_message,
                None,
            );
        }
        let mut reloaded = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
        let (mut _fortune, mut created) = reloaded.get_or_draw(
            111,
            UnlimitedUserTest::EXEMPT_ID,
            Some("2026-11-09".to_string()),
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_exempt_draws_vary(&mut self) {
        let mut results = std::collections::HashSet::new();
        for _ in 0..30 {
            let (mut fortune, mut _created) = self.store.get_or_draw(
                111,
                UnlimitedUserTest::EXEMPT_ID,
                Some("2026-11-09".to_string()),
            );
            {
                results.insert(serde_json::to_value(&((fortune.rank, fortune.number))).unwrap());
            };
        }
        __xlate_assert_cmp(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::Set(
                    (results)
                        .iter()
                        .map(|__pyv_129| __xlate_py_from_json((__pyv_129)))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
    }
    pub fn test_normal_user_stays_fixed_in_same_store(&mut self) {
        let (mut first, mut created1) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created2) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_true(
            __XlatePyVal::Bool((created1)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((created2)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            {
                let __pyo_134 = &(first);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_134),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_134.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_134.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_135 = (&__pyo_134.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_135.0).to_string()),
                                __XlatePyVal::Str((&__pyt_135.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_134.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_134.items)
                                    .iter()
                                    .map(|__pyv_136| {
                                        let __pyt_137 = (__pyv_136);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_137.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_137.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_134.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            {
                let __pyo_142 = &(second);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_142),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_142.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_142.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_143 = (&__pyo_142.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_143.0).to_string()),
                                __XlatePyVal::Str((&__pyt_143.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_142.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_142.items)
                                    .iter()
                                    .map(|__pyv_144| {
                                        let __pyt_145 = (__pyv_144);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_145.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_145.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_142.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            self.__base.long_message,
            None,
        );
    }
    pub const EXEMPT_ID: i64 = 1320705325686587408;
}

pub struct RenderTest {
    pub __base: __XlateTestCase,
}
impl RenderTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_kanji_numbers" => __xlate_catch(|| {
                            self.test_kanji_numbers();
                        }),
                        "test_render_every_rank" => __xlate_catch(|| {
                            self.test_render_every_rank();
                        }),
                        "test_longest_items_do_not_reach_footer" => __xlate_catch(|| {
                            self.test_longest_items_do_not_reach_footer();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_kanji_numbers(&mut self) {
        let mut cases = HashMap::from([
            (1, ("一").to_string()),
            (7, ("七").to_string()),
            (10, ("十").to_string()),
            (11, ("十一").to_string()),
            (20, ("二十").to_string()),
            (23, ("二十三").to_string()),
            (99, ("九十九").to_string()),
            (100, ("百").to_string()),
        ]);
        for (number, expected) in cases.iter() {
            let __ut_label_147 = vec![format!(
                "number={}",
                __xlate_py_repr(&__XlatePyVal::Int((number) as i128))
            )]
            .join(", ");
            let __ut_res_146 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::render::kanji_number(number)).to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_146 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_147, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_render_every_rank(&mut self) {
        for rank in crate::core::general::omikuji::fortunes::__data_RANKS() {
            let mut pools = (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone();
            let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
                100,
                rank,
                __xlate_index(
                    &((crate::core::general::omikuji::fortunes::__data_WAKA())
                        .get(&rank)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                        .clone()),
                    0 as i64,
                ),
                __xlate_index(
                    &((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                        .get(&rank)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                        .clone()),
                    0 as i64,
                ),
                crate::core::general::omikuji::fortunes::__data_ITEMS()
                    .iter()
                    .cloned()
                    .map(|name| {
                        (
                            name.clone(),
                            __xlate_index(
                                &((pools)
                                    .get(&name)
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("{:?}", name))
                                    })
                                    .clone()),
                                0 as i64,
                            ),
                        )
                    })
                    .collect::<Vec<_>>(),
                "normal".to_string(),
            );
            let mut data = crate::core::general::omikuji::render::render_omikuji_png(fortune);
            let __ut_label_149 = vec![format!(
                "rank={}",
                __xlate_py_repr(&__XlatePyVal::Str((rank).to_string()))
            )]
            .join(", ");
            let __ut_res_148 = __xlate_catch(|| {
                __xlate_assert_cmp(
                    __xlate_py_builtin("len", vec![__XlatePyVal::Bytes((data).clone())]),
                    __XlatePyVal::Int((10000) as i128),
                    "greater",
                    self.__base.long_message,
                    None,
                );
                let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)");
                todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
                todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            });
            if let Err((__kind, __msg)) = __ut_res_148 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_149, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_longest_items_do_not_reach_footer(&mut self) {
        let mut pools = (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
            .get("大凶")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
            .clone();
        let mut fortune = crate::core::general::omikuji::fortunes::Fortune::new(
            23,
            "大凶".to_string(),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_WAKA())
                    .get("大凶")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
                    .clone()),
                0 as i64,
            ),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                    .get("大凶")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "大凶")))
                    .clone()),
                0 as i64,
            ),
            crate::core::general::omikuji::fortunes::__data_ITEMS()
                .iter()
                .cloned()
                .map(|name| {
                    (name.clone(), {
                        let __kf = |__xlate_elem: String| ((__xlate_elem).chars().count() as i64);
                        (pools)
                            .get(&name)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                            .clone()
                            .iter()
                            .cloned()
                            .map(|__x| (__kf(__x.clone()), __x))
                            .reduce(|__a, __b| {
                                if __b.0.partial_cmp(&__a.0) == Some(std::cmp::Ordering::Greater) {
                                    __b
                                } else {
                                    __a
                                }
                            })
                            .map(|__p| __p.1)
                            .unwrap_or_else(|| {
                                __xlate_raise(
                                    "ValueError",
                                    "max() iterable argument is empty".to_string(),
                                )
                            })
                    })
                })
                .collect::<Vec<_>>(),
            "normal".to_string(),
        );
        let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGB");
        // UNIMPLEMENTED: function `is_ink` has unannotated parameter(s): px (tests/test_omikuji.py:229:8)
        let mut invaded = {
            let mut __out: Vec<_> = Vec::new();
            for y in (1898..1932).collect::<Vec<i64>>().iter() {
                for x in (50..130).collect::<Vec<i64>>().iter() {
                    if is_ink(img.getpixel(((*x), (*y)))) {
                        __out.push(((*x), (*y)));
                    }
                }
            }
            __out
        };
        __xlate_assert_eq(
            __XlatePyVal::List(
                (invaded)
                    .iter()
                    .map(|__pyv_152| {
                        let __pyt_153 = (__pyv_152);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Int((*(&__pyt_153.0)) as i128),
                            __XlatePyVal::Int((*(&__pyt_153.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
}

pub fn _fake_message(
    guild_id: i64,
    user_id: i64,
    content: String,
    bot: bool,
    webhook_id: Option<i64>,
    dm: bool,
) -> (__XlateNamespace, Vec<String>) {
    let mut replies = vec![];
    async fn reply(kwargs: HashMap<String, Value>) {
        replies.push(kwargs.clone());
    }
    let mut message = __XlateNamespace::new(vec![
        (
            "guild".to_string(),
            serde_json::to_value(
                &(if dm {
                    {
                        let _ = (());
                        serde_json::Value::Null
                    }
                } else {
                    serde_json::to_value(
                        &(__XlateNamespace::new(vec![(
                            "id".to_string(),
                            serde_json::to_value(&(guild_id)).unwrap(),
                        )])),
                    )
                    .unwrap()
                }),
            )
            .unwrap(),
        ),
        (
            "author".to_string(),
            serde_json::to_value(
                &(__XlateNamespace::new(vec![
                    ("id".to_string(), serde_json::to_value(&(user_id)).unwrap()),
                    ("bot".to_string(), serde_json::to_value(&(bot)).unwrap()),
                ])),
            )
            .unwrap(),
        ),
        (
            "content".to_string(),
            serde_json::to_value(&(content)).unwrap(),
        ),
        (
            "webhook_id".to_string(),
            serde_json::to_value(&(webhook_id)).unwrap(),
        ),
        ("reply".to_string(), serde_json::to_value(&(reply)).unwrap()),
    ]);
    (message, replies)
}

pub struct TriggerTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub now: Vec<f64>,
    pub cog: crate::core::general::omikuji::cog::OmikujiCog,
}
impl TriggerTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            now: Vec::new(),
            cog: OmikujiCog::__xlate_placeholder(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            now: Vec::new(),
            cog: OmikujiCog::__xlate_placeholder(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "_dispatch" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self._dispatch(
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                ))
                                .await;
                            });
                        }),
                        "test_ja_guild_trigger_posts_result" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_ja_guild_trigger_posts_result()).await;
                            });
                        }),
                        "test_bot_fixer_blocked_guild_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bot_fixer_blocked_guild_does_not_trigger()).await;
                            });
                        }),
                        "test_non_ja_guild_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_non_ja_guild_does_not_trigger()).await;
                            });
                        }),
                        "test_bot_author_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_bot_author_does_not_trigger()).await;
                            });
                        }),
                        "test_webhook_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_webhook_does_not_trigger()).await;
                            });
                        }),
                        "test_dm_does_not_trigger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_dm_does_not_trigger()).await;
                            });
                        }),
                        "test_no_trigger_phrase_no_post" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_no_trigger_phrase_no_post()).await;
                            });
                        }),
                        "test_exempt_user_can_trigger_repeatedly" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_exempt_user_can_trigger_repeatedly()).await;
                            });
                        }),
                        "test_cooldown_blocks_repeat_and_same_image_after" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_cooldown_blocks_repeat_and_same_image_after()).await;
                            });
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "_dispatch" => {
                            __xlate_catch_future(async {
                                (self._dispatch(
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                    todo!("UNIMPLEMENTED: cleanup method argument"),
                                ))
                                .await;
                            })
                            .await
                        }
                        "test_ja_guild_trigger_posts_result" => {
                            __xlate_catch_future(async {
                                (self.test_ja_guild_trigger_posts_result()).await;
                            })
                            .await
                        }
                        "test_bot_fixer_blocked_guild_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_bot_fixer_blocked_guild_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_non_ja_guild_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_non_ja_guild_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_bot_author_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_bot_author_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_webhook_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_webhook_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_dm_does_not_trigger" => {
                            __xlate_catch_future(async {
                                (self.test_dm_does_not_trigger()).await;
                            })
                            .await
                        }
                        "test_no_trigger_phrase_no_post" => {
                            __xlate_catch_future(async {
                                (self.test_no_trigger_phrase_no_post()).await;
                            })
                            .await
                        }
                        "test_exempt_user_can_trigger_repeatedly" => {
                            __xlate_catch_future(async {
                                (self.test_exempt_user_can_trigger_repeatedly()).await;
                            })
                            .await
                        }
                        "test_cooldown_blocks_repeat_and_same_image_after" => {
                            __xlate_catch_future(async {
                                (self.test_cooldown_blocks_repeat_and_same_image_after()).await;
                            })
                            .await
                        }
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:257:8)
        self.now = vec![1000.0];
        self.cog = OmikujiCog::new(
            __XlateNamespace::new(vec![]),
            OmikujiStore::new(
                serde_json::to_value(
                    &(std::path::PathBuf::from(&self._tmp.name())
                        .join(&"omikuji.json")
                        .to_string_lossy()
                        .into_owned()),
                )
                .unwrap(),
            ),
            || __xlate_index(&(self.now), 0 as i64),
        );
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub async fn _dispatch<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_dispatch` has unannotated parameter `message`")
    }
    pub async fn test_ja_guild_trigger_posts_result(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            false,
        );
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_156| __XlatePyVal::Str((__pyv_156).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("file").to_string()),
            __xlate_py_subscript(
                __XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_159| __XlatePyVal::Str((__pyv_159).to_string()))
                        .collect(),
                ),
                __XlatePyVal::Int((0) as i128),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_bot_fixer_blocked_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            false,
        );
        // UNIMPLEMENTED: unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) (tests/test_omikuji.py:282:8)
        guard.assert_awaited_once();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_161| __XlatePyVal::Str((__pyv_161).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_non_ja_guild_does_not_trigger(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            false,
        );
        (self._dispatch(message, "en".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_163| __XlatePyVal::Str((__pyv_163).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_bot_author_does_not_trigger(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            true,
            { None },
            false,
        );
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_165| __XlatePyVal::Str((__pyv_165).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_webhook_does_not_trigger(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            Some(999),
            false,
        );
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_167| __XlatePyVal::Str((__pyv_167).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_dm_does_not_trigger(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            true,
        );
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_169| __XlatePyVal::Str((__pyv_169).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_no_trigger_phrase_no_post(&mut self) {
        let (mut message, mut replies) =
            _fake_message(111, 222, "こんにちは".to_string(), false, { None }, false);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::List(
                (replies)
                    .iter()
                    .map(|__pyv_171| __XlatePyVal::Str((__pyv_171).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_exempt_user_can_trigger_repeatedly(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            1320705325686587408,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            false,
        );
        (self._dispatch(message, "ja".to_string())).await;
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_174| __XlatePyVal::Str((__pyv_174).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_cooldown_blocks_repeat_and_same_image_after(&mut self) {
        let (mut message, mut replies) = _fake_message(
            111,
            222,
            "おみくじ引きたい".to_string(),
            false,
            { None },
            false,
        );
        (self._dispatch(message, "ja".to_string())).await;
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_177| __XlatePyVal::Str((__pyv_177).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_index(&(self.now), 0 as i64) += ((31) as f64);
        (self._dispatch(message, "ja".to_string())).await;
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_180| __XlatePyVal::Str((__pyv_180).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        let mut first_bytes =
            __xlate_str_index(&__xlate_index(&(replies), 0 as i64), "file" as i64)
                .fp
                .getvalue();
        let mut second_bytes =
            __xlate_str_index(&__xlate_index(&(replies), 1 as i64), "file" as i64)
                .fp
                .getvalue();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct PanelTest {
    pub __base: __XlateTestCase,
}
impl PanelTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_panel_posts_publicly_then_cooldown_is_ephemeral())
                                        .await;
                                });
                            })
                        }
                        "test_exempt_user_panel_is_not_cooldowned" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_exempt_user_panel_is_not_cooldowned()).await;
                            });
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral" => {
                            __xlate_catch_future(async {
                                (self.test_panel_posts_publicly_then_cooldown_is_ephemeral()).await;
                            })
                            .await
                        }
                        "test_exempt_user_panel_is_not_cooldowned" => {
                            __xlate_catch_future(async {
                                (self.test_exempt_user_panel_is_not_cooldowned()).await;
                            })
                            .await
                        }
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub async fn test_panel_posts_publicly_then_cooldown_is_ephemeral(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:335:8)
        let mut tmp = __XlateTempDir::new(None, None, None, false, true);
        {
            let __cleanup_recv = (tmp).clone();
            self.__base
                .cleanups
                .push(__XlateCleanup::Closure(Box::new(move || {
                    __cleanup_recv.cleanup();
                })));
        };
        let mut cog = OmikujiCog::new(
            __XlateNamespace::new(vec![]),
            OmikujiStore::new(
                serde_json::to_value(
                    &(std::path::PathBuf::from(&tmp.name())
                        .join(&"omikuji.json")
                        .to_string_lossy()
                        .into_owned()),
                )
                .unwrap(),
            ),
            || 1000.0,
        );
        let mut sent = vec![];
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _Response {}
        impl _Response {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn send_message(&self, args: Vec<Value>, mut kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content".to_string(), __xlate_index(&(args), 0 as i64));
                }
                sent.push(kwargs.clone());
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            (
                "guild_id".to_string(),
                serde_json::to_value(&(111)).unwrap(),
            ),
            (
                "user".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![
                        ("id".to_string(), serde_json::to_value(&(222)).unwrap()),
                        (
                            "display_name".to_string(),
                            serde_json::to_value(&("テスト")).unwrap(),
                        ),
                    ])),
                )
                .unwrap(),
            ),
            (
                "response".to_string(),
                serde_json::to_value(&(_Response())).unwrap(),
            ),
        ]);
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_exempt_user_panel_is_not_cooldowned(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:366:8)
        let mut tmp = __XlateTempDir::new(None, None, None, false, true);
        {
            let __cleanup_recv = (tmp).clone();
            self.__base
                .cleanups
                .push(__XlateCleanup::Closure(Box::new(move || {
                    __cleanup_recv.cleanup();
                })));
        };
        let mut cog = OmikujiCog::new(
            __XlateNamespace::new(vec![]),
            OmikujiStore::new(
                serde_json::to_value(
                    &(std::path::PathBuf::from(&tmp.name())
                        .join(&"omikuji.json")
                        .to_string_lossy()
                        .into_owned()),
                )
                .unwrap(),
            ),
            || 1000.0,
        );
        let mut sent = vec![];
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _Response {}
        impl _Response {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn send_message(&self, args: Vec<Value>, mut kwargs: HashMap<String, Value>) {
                if !(args).is_empty() {
                    kwargs.insert("content".to_string(), __xlate_index(&(args), 0 as i64));
                }
                sent.push(kwargs.clone());
            }
        }
        let mut interaction = __XlateNamespace::new(vec![
            (
                "guild_id".to_string(),
                serde_json::to_value(&(111)).unwrap(),
            ),
            (
                "user".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![
                        (
                            "id".to_string(),
                            serde_json::to_value(&(1320705325686587408)).unwrap(),
                        ),
                        (
                            "display_name".to_string(),
                            serde_json::to_value(&("本人")).unwrap(),
                        ),
                    ])),
                )
                .unwrap(),
            ),
            (
                "response".to_string(),
                serde_json::to_value(&(_Response())).unwrap(),
            ),
        ]);
        (cog.open_panel(interaction)).await;
        (cog.open_panel(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((sent).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct FormatWeightsTest {
    pub __base: __XlateTestCase,
}
impl FormatWeightsTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_format_weights_sum_to_100" => __xlate_catch(|| {
                            self.test_format_weights_sum_to_100();
                        }),
                        "test_format_boundaries" => __xlate_catch(|| {
                            self.test_format_boundaries();
                        }),
                        "test_each_format_rank_table_sums_to_100" => __xlate_catch(|| {
                            self.test_each_format_rank_table_sums_to_100();
                        }),
                        "test_luxury_rank_boundaries" => __xlate_catch(|| {
                            self.test_luxury_rank_boundaries();
                        }),
                        "test_luxury_never_picks_zero_weight_ranks" => __xlate_catch(|| {
                            self.test_luxury_never_picks_zero_weight_ranks();
                        }),
                        "test_gaming_rank_boundaries" => __xlate_catch(|| {
                            self.test_gaming_rank_boundaries();
                        }),
                        "test_gaming_never_picks_suekyou" => __xlate_catch(|| {
                            self.test_gaming_never_picks_suekyou();
                        }),
                        "test_spicy_rank_boundaries" => __xlate_catch(|| {
                            self.test_spicy_rank_boundaries();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_format_weights_sum_to_100(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_FORMATS())
                    .iter()
                    .map(|__pyv_183| __XlatePyVal::Str((__pyv_183).to_string()))
                    .collect(),
            ),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Str(("normal").to_string()),
                __XlatePyVal::Str(("luxury").to_string()),
                __XlatePyVal::Str(("spicy").to_string()),
                __XlatePyVal::Str(("gaming").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_FORMAT_WEIGHTS())
                        .iter()
                        .map(|__pyv_186| __XlatePyVal::Int((*(__pyv_186)) as i128))
                        .collect(),
                )],
            ),
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_FORMATS())
                        .iter()
                        .map(|__pyv_189| __XlatePyVal::Str((__pyv_189).to_string()))
                        .collect(),
                )],
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "sum",
                vec![__XlatePyVal::List(
                    (crate::core::general::omikuji::fortunes::__data_FORMAT_WEIGHTS())
                        .iter()
                        .map(|__pyv_192| __XlatePyVal::Int((*(__pyv_192)) as i128))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "normal".to_string()),
            (55, "normal".to_string()),
            (56, "luxury".to_string()),
            (70, "luxury".to_string()),
            (71, "spicy".to_string()),
            (95, "spicy".to_string()),
            (96, "gaming".to_string()),
            (100, "gaming".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_194 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_193 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_format(_FixedRoll::new(
                            serde_json::to_value(&(roll)).unwrap(),
                        )))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_193 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_194, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_each_format_rank_table_sums_to_100(&mut self) {
        __xlate_assert_eq(
            __xlate_py_set_of(__XlatePyVal::Dict(
                (crate::core::general::omikuji::fortunes::__data_FORMAT_RANK_WEIGHTS())
                    .iter()
                    .map(|(__pyk_201, __pyv_202)| {
                        (
                            __XlatePyVal::Str((__pyk_201).to_string()),
                            __XlatePyVal::List(
                                (__pyv_202)
                                    .iter()
                                    .map(|__pyv_203| __XlatePyVal::Int((*(__pyv_203)) as i128))
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
            )),
            __xlate_py_set_of(__XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_FORMATS())
                    .iter()
                    .map(|__pyv_206| __XlatePyVal::Str((__pyv_206).to_string()))
                    .collect(),
            )),
            self.__base.long_message,
            None,
        );
        for fmt in crate::core::general::omikuji::fortunes::__data_FORMATS() {
            let mut weights =
                (crate::core::general::omikuji::fortunes::__data_FORMAT_RANK_WEIGHTS())
                    .get(&fmt)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", fmt)))
                    .clone();
            __xlate_assert_eq(
                __xlate_py_builtin(
                    "len",
                    vec![__XlatePyVal::List(
                        (weights)
                            .iter()
                            .map(|__pyv_209| __XlatePyVal::Int((*(__pyv_209)) as i128))
                            .collect(),
                    )],
                ),
                __xlate_py_builtin(
                    "len",
                    vec![__XlatePyVal::List(
                        (crate::core::general::omikuji::fortunes::__data_RANKS())
                            .iter()
                            .map(|__pyv_212| __XlatePyVal::Str((__pyv_212).to_string()))
                            .collect(),
                    )],
                ),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
            __xlate_assert_eq(
                __xlate_py_builtin(
                    "sum",
                    vec![__XlatePyVal::List(
                        (weights)
                            .iter()
                            .map(|__pyv_215| __XlatePyVal::Int((*(__pyv_215)) as i128))
                            .collect(),
                    )],
                ),
                __XlatePyVal::Int((100) as i128),
                self.__base.long_message,
                Some(format!("{}", fmt)),
            );
        }
        __xlate_assert_eq(
            __XlatePyVal::List(
                ((crate::core::general::omikuji::fortunes::__data_FORMAT_RANK_WEIGHTS())
                    .get("normal")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "normal")))
                    .clone())
                .iter()
                .map(|__pyv_216| __XlatePyVal::Int((*(__pyv_216)) as i128))
                .collect(),
            ),
            __XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_RANK_WEIGHTS())
                    .iter()
                    .map(|__pyv_218| __XlatePyVal::Int((*(__pyv_218)) as i128))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_luxury_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (22, "大吉".to_string()),
            (23, "中吉".to_string()),
            (44, "中吉".to_string()),
            (45, "小吉".to_string()),
            (62, "小吉".to_string()),
            (63, "吉".to_string()),
            (84, "吉".to_string()),
            (85, "半吉".to_string()),
            (89, "半吉".to_string()),
            (90, "末吉".to_string()),
            (95, "末吉".to_string()),
            (96, "末小吉".to_string()),
            (97, "末小吉".to_string()),
            (98, "凶".to_string()),
            (99, "凶".to_string()),
            (100, "小凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_220 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_219 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "luxury".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_219 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_220, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_luxury_never_picks_zero_weight_ranks(&mut self) {
        for roll in 1..101 {
            __xlate_assert_not_in(
                __XlatePyVal::Str(
                    (crate::core::general::omikuji::fortunes::pick_rank(
                        _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                        "luxury".to_string(),
                    ))
                    .to_string(),
                ),
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str(("半凶").to_string()),
                    __XlatePyVal::Str(("末凶").to_string()),
                    __XlatePyVal::Str(("大凶").to_string()),
                ]),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_gaming_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (18, "大吉".to_string()),
            (19, "中吉".to_string()),
            (38, "中吉".to_string()),
            (39, "小吉".to_string()),
            (54, "小吉".to_string()),
            (55, "吉".to_string()),
            (76, "吉".to_string()),
            (77, "半吉".to_string()),
            (82, "半吉".to_string()),
            (83, "末吉".to_string()),
            (90, "末吉".to_string()),
            (91, "末小吉".to_string()),
            (93, "末小吉".to_string()),
            (94, "凶".to_string()),
            (97, "凶".to_string()),
            (98, "小凶".to_string()),
            (99, "半凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_222 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_221 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "gaming".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_221 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_222, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
    pub fn test_gaming_never_picks_suekyou(&mut self) {
        for roll in 1..101 {
            __xlate_assert_ne(
                __XlatePyVal::Str(
                    (crate::core::general::omikuji::fortunes::pick_rank(
                        _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                        "gaming".to_string(),
                    ))
                    .to_string(),
                ),
                __XlatePyVal::Str(("末凶").to_string()),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_spicy_rank_boundaries(&mut self) {
        let mut boundaries = vec![
            (1, "大吉".to_string()),
            (4, "大吉".to_string()),
            (5, "中吉".to_string()),
            (12, "中吉".to_string()),
            (13, "小吉".to_string()),
            (22, "小吉".to_string()),
            (23, "吉".to_string()),
            (38, "吉".to_string()),
            (39, "半吉".to_string()),
            (46, "半吉".to_string()),
            (47, "末吉".to_string()),
            (58, "末吉".to_string()),
            (59, "末小吉".to_string()),
            (64, "末小吉".to_string()),
            (65, "凶".to_string()),
            (80, "凶".to_string()),
            (81, "小凶".to_string()),
            (87, "小凶".to_string()),
            (88, "半凶".to_string()),
            (92, "半凶".to_string()),
            (93, "末凶".to_string()),
            (96, "末凶".to_string()),
            (97, "大凶".to_string()),
            (100, "大凶".to_string()),
        ];
        for (roll, expected) in boundaries {
            let __ut_label_224 = vec![format!(
                "roll={}",
                __xlate_py_repr(&__XlatePyVal::Int((roll) as i128))
            )]
            .join(", ");
            let __ut_res_223 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str(
                        (crate::core::general::omikuji::fortunes::pick_rank(
                            _FixedRoll::new(serde_json::to_value(&(roll)).unwrap()),
                            "spicy".to_string(),
                        ))
                        .to_string(),
                    ),
                    __XlatePyVal::Str((expected).to_string()),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_223 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_224, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
}

pub struct FormatStorageTest {
    pub __base: __XlateTestCase,
}
impl FormatStorageTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_draw_includes_a_format" => __xlate_catch(|| {
                            self.test_draw_includes_a_format();
                        }),
                        "test_seeded_draws_cover_all_formats" => __xlate_catch(|| {
                            self.test_seeded_draws_cover_all_formats();
                        }),
                        "test_round_trip_preserves_format" => __xlate_catch(|| {
                            self.test_round_trip_preserves_format();
                        }),
                        "test_legacy_record_without_format_is_normal" => __xlate_catch(|| {
                            self.test_legacy_record_without_format_is_normal();
                        }),
                        "test_unknown_format_falls_back_to_normal" => __xlate_catch(|| {
                            self.test_unknown_format_falls_back_to_normal();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune(&mut self, fmt: String) -> crate::core::general::omikuji::fortunes::Fortune {
        crate::core::general::omikuji::fortunes::Fortune::new(
            7,
            "吉".to_string(),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_WAKA())
                    .get("吉")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "吉")))
                    .clone()),
                0 as i64,
            ),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                    .get("吉")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "吉")))
                    .clone()),
                0 as i64,
            ),
            crate::core::general::omikuji::fortunes::__data_ITEMS()
                .iter()
                .cloned()
                .map(|n| {
                    (
                        n.clone(),
                        __xlate_index(
                            &(((crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
                                .get("吉")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "吉")))
                                .clone())
                            .get(&n)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", n)))
                            .clone()),
                            0 as i64,
                        ),
                    )
                })
                .collect::<Vec<_>>(),
            fmt,
        )
    }
    pub fn test_draw_includes_a_format(&mut self) {
        let mut fortune = crate::core::general::omikuji::fortunes::draw_fortune(
            crate::core::general::omikuji::fortunes::seeded_rng(1, 2, "2026-11-09".to_string()),
        );
        __xlate_assert_in(
            __XlatePyVal::Str((fortune.format).to_string()),
            __XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_FORMATS())
                    .iter()
                    .map(|__pyv_226| __XlatePyVal::Str((__pyv_226).to_string()))
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_seeded_draws_cover_all_formats(&mut self) {
        let mut seen = (0..300)
            .collect::<Vec<i64>>()
            .iter()
            .map(|user| {
                (crate::core::general::omikuji::fortunes::draw_fortune(
                    crate::core::general::omikuji::fortunes::seeded_rng(
                        1,
                        (*user),
                        "2026-11-09".to_string(),
                    ),
                )
                .format)
                    .clone()
            })
            .collect::<std::collections::HashSet<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Set(
                (seen)
                    .iter()
                    .map(|__pyv_228| __XlatePyVal::Str((__pyv_228).to_string()))
                    .collect(),
            ),
            __xlate_py_set_of(__XlatePyVal::List(
                (crate::core::general::omikuji::fortunes::__data_FORMATS())
                    .iter()
                    .map(|__pyv_231| __XlatePyVal::Str((__pyv_231).to_string()))
                    .collect(),
            )),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_round_trip_preserves_format(&mut self) {
        for fmt in crate::core::general::omikuji::fortunes::__data_FORMATS() {
            let mut fortune = self._fortune(fmt);
            __xlate_assert_eq(
                {
                    let __pyo_236 = &(crate::core::general::omikuji::fortunes::Fortune::from_dict(
                        &(fortune.to_dict()),
                    ));
                    __XlatePyVal::Object(
                        format!("{:?}", __pyo_236),
                        "Fortune".to_string(),
                        vec![
                            (
                                "number".to_string(),
                                __XlatePyVal::Int((*(&__pyo_236.number)) as i128),
                            ),
                            (
                                "rank".to_string(),
                                __XlatePyVal::Str((&__pyo_236.rank).to_string()),
                            ),
                            ("waka".to_string(), {
                                let __pyt_237 = (&__pyo_236.waka);
                                __XlatePyVal::Tuple(vec![
                                    __XlatePyVal::Str((&__pyt_237.0).to_string()),
                                    __XlatePyVal::Str((&__pyt_237.1).to_string()),
                                ])
                            }),
                            (
                                "summary".to_string(),
                                __XlatePyVal::Str((&__pyo_236.summary).to_string()),
                            ),
                            (
                                "items".to_string(),
                                __XlatePyVal::List(
                                    (&__pyo_236.items)
                                        .iter()
                                        .map(|__pyv_238| {
                                            let __pyt_239 = (__pyv_238);
                                            __XlatePyVal::Tuple(vec![
                                                __XlatePyVal::Str((&__pyt_239.0).to_string()),
                                                __XlatePyVal::Str((&__pyt_239.1).to_string()),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                            (
                                "format".to_string(),
                                __XlatePyVal::Str((&__pyo_236.format).to_string()),
                            ),
                        ],
                        vec!["Fortune".to_string()],
                    )
                },
                {
                    let __pyo_244 = &(fortune);
                    __XlatePyVal::Object(
                        format!("{:?}", __pyo_244),
                        "Fortune".to_string(),
                        vec![
                            (
                                "number".to_string(),
                                __XlatePyVal::Int((*(&__pyo_244.number)) as i128),
                            ),
                            (
                                "rank".to_string(),
                                __XlatePyVal::Str((&__pyo_244.rank).to_string()),
                            ),
                            ("waka".to_string(), {
                                let __pyt_245 = (&__pyo_244.waka);
                                __XlatePyVal::Tuple(vec![
                                    __XlatePyVal::Str((&__pyt_245.0).to_string()),
                                    __XlatePyVal::Str((&__pyt_245.1).to_string()),
                                ])
                            }),
                            (
                                "summary".to_string(),
                                __XlatePyVal::Str((&__pyo_244.summary).to_string()),
                            ),
                            (
                                "items".to_string(),
                                __XlatePyVal::List(
                                    (&__pyo_244.items)
                                        .iter()
                                        .map(|__pyv_246| {
                                            let __pyt_247 = (__pyv_246);
                                            __XlatePyVal::Tuple(vec![
                                                __XlatePyVal::Str((&__pyt_247.0).to_string()),
                                                __XlatePyVal::Str((&__pyt_247.1).to_string()),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                            (
                                "format".to_string(),
                                __XlatePyVal::Str((&__pyo_244.format).to_string()),
                            ),
                        ],
                        vec!["Fortune".to_string()],
                    )
                },
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_legacy_record_without_format_is_normal(&mut self) {
        let mut raw = self._fortune("luxury".to_string()).to_dict();
        __xlate_value_delete(&mut raw, &serde_json::to_value(&("format")).unwrap());
        __xlate_assert_eq(
            __XlatePyVal::Str(
                (crate::core::general::omikuji::fortunes::Fortune::from_dict(&(raw)).format)
                    .to_string(),
            ),
            __XlatePyVal::Str(("normal").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_unknown_format_falls_back_to_normal(&mut self) {
        let mut raw = self._fortune("luxury".to_string()).to_dict();
        raw["format"] = serde_json::to_value(&("rainbow")).unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Str(
                (crate::core::general::omikuji::fortunes::Fortune::from_dict(&(raw)).format)
                    .to_string(),
            ),
            __XlatePyVal::Str(("normal").to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct FormatDailyFixTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub path: String,
    pub store: crate::core::general::omikuji::store::OmikujiStore,
}
impl FormatDailyFixTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: OmikujiStore::__xlate_placeholder(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            path: String::new(),
            store: OmikujiStore::__xlate_placeholder(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "test_format_is_fixed_within_a_day" => __xlate_catch(|| {
                            self.test_format_is_fixed_within_a_day();
                        }),
                        "test_unlimited_user_redraws_format_too" => __xlate_catch(|| {
                            self.test_unlimited_user_redraws_format_too();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self.path = std::path::PathBuf::from(&self._tmp.name())
            .join(&"omikuji.json")
            .to_string_lossy()
            .into_owned();
        self.store = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
    }
    pub fn tearDown(&mut self) {
        self._tmp.cleanup();
    }
    pub fn test_format_is_fixed_within_a_day(&mut self) {
        let (mut first, _) = self
            .store
            .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        let (mut second, mut created) =
            self.store
                .get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((first.format).to_string()),
            __XlatePyVal::Str((second.format).to_string()),
            self.__base.long_message,
            None,
        );
        let mut reloaded = OmikujiStore::new(serde_json::to_value(&(self.path)).unwrap());
        let (mut third, mut created3) =
            reloaded.get_or_draw(111, 222, Some("2026-11-09".to_string()));
        __xlate_assert_false(
            __XlatePyVal::Bool((created3)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            {
                let __pyo_252 = &(third);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_252),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_252.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_252.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_253 = (&__pyo_252.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_253.0).to_string()),
                                __XlatePyVal::Str((&__pyt_253.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_252.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_252.items)
                                    .iter()
                                    .map(|__pyv_254| {
                                        let __pyt_255 = (__pyv_254);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_255.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_255.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_252.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            {
                let __pyo_260 = &(first);
                __XlatePyVal::Object(
                    format!("{:?}", __pyo_260),
                    "Fortune".to_string(),
                    vec![
                        (
                            "number".to_string(),
                            __XlatePyVal::Int((*(&__pyo_260.number)) as i128),
                        ),
                        (
                            "rank".to_string(),
                            __XlatePyVal::Str((&__pyo_260.rank).to_string()),
                        ),
                        ("waka".to_string(), {
                            let __pyt_261 = (&__pyo_260.waka);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_261.0).to_string()),
                                __XlatePyVal::Str((&__pyt_261.1).to_string()),
                            ])
                        }),
                        (
                            "summary".to_string(),
                            __XlatePyVal::Str((&__pyo_260.summary).to_string()),
                        ),
                        (
                            "items".to_string(),
                            __XlatePyVal::List(
                                (&__pyo_260.items)
                                    .iter()
                                    .map(|__pyv_262| {
                                        let __pyt_263 = (__pyv_262);
                                        __XlatePyVal::Tuple(vec![
                                            __XlatePyVal::Str((&__pyt_263.0).to_string()),
                                            __XlatePyVal::Str((&__pyt_263.1).to_string()),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "format".to_string(),
                            __XlatePyVal::Str((&__pyo_260.format).to_string()),
                        ),
                    ],
                    vec!["Fortune".to_string()],
                )
            },
            self.__base.long_message,
            None,
        );
    }
    pub fn test_unlimited_user_redraws_format_too(&mut self) {
        let mut formats = std::collections::HashSet::new();
        for _ in 0..60 {
            let (mut fortune, mut _created) =
                self.store
                    .get_or_draw(111, 1320705325686587408, Some("2026-11-09".to_string()));
            {
                formats.insert(serde_json::to_value(&(fortune.format)).unwrap());
            };
        }
        __xlate_assert_cmp(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::Set(
                    (formats)
                        .iter()
                        .map(|__pyv_266| __xlate_py_from_json((__pyv_266)))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
    }
}

pub struct RenderFormatTest {
    pub __base: __XlateTestCase,
}
impl RenderFormatTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_render_every_format" => __xlate_catch(|| {
                            self.test_render_every_format();
                        }),
                        "test_luxury_header_differs_from_normal" => __xlate_catch(|| {
                            self.test_luxury_header_differs_from_normal();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune(
        &mut self,
        fmt: String,
        rank: String,
    ) -> crate::core::general::omikuji::fortunes::Fortune {
        let mut pools = (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone();
        crate::core::general::omikuji::fortunes::Fortune::new(
            100,
            rank,
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_WAKA())
                    .get(&rank)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                    .clone()),
                0 as i64,
            ),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                    .get(&rank)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                    .clone()),
                0 as i64,
            ),
            crate::core::general::omikuji::fortunes::__data_ITEMS()
                .iter()
                .cloned()
                .map(|name| {
                    (
                        name.clone(),
                        __xlate_index(
                            &((pools)
                                .get(&name)
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                                .clone()),
                            0 as i64,
                        ),
                    )
                })
                .collect::<Vec<_>>(),
            fmt,
        )
    }
    pub fn test_render_every_format(&mut self) {
        let mut expected_paper = serde_json::Value::Object(
            vec![
                (
                    ("normal").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(247)).unwrap(),
                            serde_json::to_value(&(242)).unwrap(),
                            serde_json::to_value(&(231)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(36)).unwrap(),
                            serde_json::to_value(&(28)).unwrap(),
                            serde_json::to_value(&(20)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("spicy").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(252)).unwrap(),
                            serde_json::to_value(&(252)).unwrap(),
                            serde_json::to_value(&(250)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("gaming").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::to_value(&(247)).unwrap(),
                            serde_json::to_value(&(242)).unwrap(),
                            serde_json::to_value(&(231)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        for fmt in crate::core::general::omikuji::fortunes::__data_FORMATS() {
            for rank in {
                let __t = (("大吉".to_string(), "大凶".to_string()));
                vec![__t.0.clone(), __t.1.clone()].into_iter()
            } {
                let mut data = crate::core::general::omikuji::render::render_omikuji_png(
                    self._fortune(fmt, rank),
                );
                let __ut_label_268 = vec![
                    format!(
                        "format={}",
                        __xlate_py_repr(&__XlatePyVal::Str((fmt).to_string()))
                    ),
                    format!(
                        "rank={}",
                        __xlate_py_repr(&__XlatePyVal::Str((rank).to_string()))
                    ),
                ]
                .join(", ");
                let __ut_res_267 = __xlate_catch(|| {
                    __xlate_assert_cmp(
                        __xlate_py_builtin("len", vec![__XlatePyVal::Bytes((data).clone())]),
                        __XlatePyVal::Int((10000) as i128),
                        "greater",
                        self.__base.long_message,
                        None,
                    );
                    let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGB");
                    todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
                    todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
                });
                if let Err((__kind, __msg)) = __ut_res_267 {
                    if __kind == "AssertionError" {
                        self.__base
                            .sub_failures
                            .push((__ut_label_268, __kind, __msg));
                    } else {
                        __xlate_raise(&__kind, __msg);
                    }
                }
            }
        }
    }
    pub fn test_luxury_header_differs_from_normal(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((R._THEMES)
                    .get("luxury")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "luxury")))
                    .clone()
                    .header)
                    .to_string(),
            ),
            __XlatePyVal::Str(("黄金おみくじ").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((R._THEMES)
                    .get("normal")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "normal")))
                    .clone()
                    .header)
                    .to_string(),
            ),
            __XlatePyVal::Str(("おみくじ").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((R._THEMES)
                    .get("spicy")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "spicy")))
                    .clone()
                    .header)
                    .to_string(),
            ),
            __XlatePyVal::Str(("おみくじ").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((R._THEMES)
                    .get("gaming")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "gaming")))
                    .clone()
                    .header)
                    .to_string(),
            ),
            __XlatePyVal::Str(("ゲーミングおみくじ").to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct RenderGamingTest {
    pub __base: __XlateTestCase,
}
impl RenderGamingTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_fortune" => __xlate_catch(|| {
                            self._fortune(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_gaming_renders_animated_gif" => __xlate_catch(|| {
                            self.test_gaming_renders_animated_gif();
                        }),
                        "test_other_formats_stay_png" => __xlate_catch(|| {
                            self.test_other_formats_stay_png();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _fortune(
        &mut self,
        fmt: String,
        rank: String,
    ) -> crate::core::general::omikuji::fortunes::Fortune {
        let mut pools = (crate::core::general::omikuji::fortunes::__data_ITEM_FORTUNES())
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone();
        crate::core::general::omikuji::fortunes::Fortune::new(
            100,
            rank,
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_WAKA())
                    .get(&rank)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                    .clone()),
                0 as i64,
            ),
            __xlate_index(
                &((crate::core::general::omikuji::fortunes::__data_SUMMARIES())
                    .get(&rank)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                    .clone()),
                0 as i64,
            ),
            crate::core::general::omikuji::fortunes::__data_ITEMS()
                .iter()
                .cloned()
                .map(|name| {
                    (
                        name.clone(),
                        __xlate_index(
                            &((pools)
                                .get(&name)
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                                .clone()),
                            0 as i64,
                        ),
                    )
                })
                .collect::<Vec<_>>(),
            fmt,
        )
    }
    pub fn test_gaming_renders_animated_gif(&mut self) {
        let (mut data, mut filename) = crate::core::general::omikuji::render::render_omikuji_image(
            self._fortune("gaming".to_string(), "大吉".to_string()),
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((filename).to_string()),
            __XlatePyVal::Str(("omikuji.gif").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_method(
                __XlatePyVal::Bytes((data).clone()),
                "startswith",
                vec![__XlatePyVal::Bytes((vec![71u8, 73u8, 70u8, 56u8]).clone())],
            ),
            self.__base.long_message,
            None,
        );
        let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        img.seek(0);
        let mut first = img.convert("RGB").getpixel((29, 990));
        img.seek(__floordiv(
            crate::core::general::omikuji::render::GAMING_FRAMES,
            2,
        ));
        let mut middle = img.convert("RGB").getpixel((29, 990));
        todo!("UNIMPLEMENTED: assertNotEqual: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
    }
    pub fn test_other_formats_stay_png(&mut self) {
        for fmt in {
            let __t = ((
                "normal".to_string(),
                "luxury".to_string(),
                "spicy".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let (mut data, mut filename) =
                crate::core::general::omikuji::render::render_omikuji_image(
                    self._fortune(fmt, "大吉".to_string()),
                );
            let __ut_label_270 = vec![format!(
                "format={}",
                __xlate_py_repr(&__XlatePyVal::Str((fmt).to_string()))
            )]
            .join(", ");
            let __ut_res_269 = __xlate_catch(|| {
                __xlate_assert_eq(
                    __XlatePyVal::Str((filename).to_string()),
                    __XlatePyVal::Str(("omikuji.png").to_string()),
                    self.__base.long_message,
                    None,
                );
                __xlate_assert_true(
                    __xlate_py_method(
                        __XlatePyVal::Bytes((data).clone()),
                        "startswith",
                        vec![__XlatePyVal::Bytes((vec![137u8, 80u8, 78u8, 71u8]).clone())],
                    ),
                    self.__base.long_message,
                    None,
                );
            });
            if let Err((__kind, __msg)) = __ut_res_269 {
                if __kind == "AssertionError" {
                    self.__base
                        .sub_failures
                        .push((__ut_label_270, __kind, __msg));
                } else {
                    __xlate_raise(&__kind, __msg);
                }
            }
        }
    }
}

pub struct RegistryTest {
    pub __base: __XlateTestCase,
}
impl RegistryTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_omikuji_is_registered_in_fortune_genre" => __xlate_catch(|| {
                            self.test_omikuji_is_registered_in_fortune_genre();
                        }),
                        "test_cog_module_loads" => __xlate_catch(|| {
                            self.test_cog_module_loads();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_omikuji_is_registered_in_fortune_genre(&mut self) {
        // project import `core.general` resolved via crate::
        use crate::core::general::common::GENERAL_GENRES;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __XlatePyVal::Dict(
                        GENERAL_GENRES
                            .iter()
                            .map(|__pyv_273| {
                                (__XlatePyVal::Str((&__pyv_273.0).to_string()), {
                                    let __pyt_274 = (&__pyv_273.1);
                                    __XlatePyVal::Tuple(vec![
                                        __XlatePyVal::Str((&__pyt_274.0).to_string()),
                                        __XlatePyVal::Str((&__pyt_274.1).to_string()),
                                    ])
                                })
                            })
                            .collect(),
                    ),
                    __XlatePyVal::Str(("fortune").to_string()),
                ),
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("占い").to_string()),
            self.__base.long_message,
            None,
        );
        let mut spec = crate::core::general::action_registry::default_registry()
            .get("general:omikuji".to_string(), { None });
        {
            let __v = match &(spec) {
                Some(__pyv_278) => {
                    let __pyo_279 = (__pyv_278);
                    __XlatePyVal::Object(
                        format!("{:?}", __pyo_279),
                        "ActionSpec".to_string(),
                        vec![
                            (
                                "id".to_string(),
                                __XlatePyVal::Str((&__pyo_279.id).to_string()),
                            ),
                            (
                                "root".to_string(),
                                __XlatePyVal::Str((&__pyo_279.root).to_string()),
                            ),
                            (
                                "value".to_string(),
                                __XlatePyVal::Str((&__pyo_279.value).to_string()),
                            ),
                            (
                                "label".to_string(),
                                __XlatePyVal::Str((&__pyo_279.label).to_string()),
                            ),
                            (
                                "genre".to_string(),
                                __XlatePyVal::Str((&__pyo_279.genre).to_string()),
                            ),
                            (
                                "genre_label".to_string(),
                                __XlatePyVal::Str((&__pyo_279.genre_label).to_string()),
                            ),
                            (
                                "description".to_string(),
                                __XlatePyVal::Str((&__pyo_279.description).to_string()),
                            ),
                            (
                                "permission".to_string(),
                                match (&__pyo_279.permission) {
                                    Some(__pyv_280) => __XlatePyVal::Str((__pyv_280).to_string()),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "risk".to_string(),
                                __XlatePyVal::Str((&__pyo_279.risk).to_string()),
                            ),
                            (
                                "executor".to_string(),
                                __XlatePyVal::Str((&__pyo_279.executor).to_string()),
                            ),
                        ],
                        vec!["ActionSpec".to_string()],
                    )
                }
                None => __XlatePyVal::Null,
            };
            if matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "unexpectedly None".to_string(),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((spec)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .genre
                    .clone())
                .to_string(),
            ),
            __XlatePyVal::Str(("fortune").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((spec)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .label
                    .clone())
                .to_string(),
            ),
            __XlatePyVal::Str(("おみくじ").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_cog_module_loads(&mut self) {
        // UNIMPLEMENTED: project import `core.general.omikuji.cog` has unresolved symbol(s): OmikujiCog (tests/test_omikuji.py:623:8)
        // import discord.ext (subset mapped)
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !Vec::<String>::new().contains(&(ROOT)) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_omikuji",
                    &[
                        (
                            "RankWeightsTest",
                            &["test_rank_boundaries", "test_weights_sum_to_100"],
                        ),
                        (
                            "PoolCoverageTest",
                            &[
                                "test_all_ranks_have_full_pools",
                                "test_bad_ranks_have_no_contradictory_texts",
                                "test_daikichi_has_no_negative_texts",
                                "test_text_lengths_fit_the_slip_layout",
                            ],
                        ),
                        (
                            "DailyFixTest",
                            &[
                                "test_next_day_redraws",
                                "test_same_day_same_result",
                                "test_seeded_draw_is_deterministic",
                                "test_store_survives_reload",
                                "test_users_are_independent",
                            ],
                        ),
                        (
                            "UnlimitedUserTest",
                            &[
                                "test_exempt_draws_vary",
                                "test_exempt_id_is_registered",
                                "test_exempt_user_is_never_fixed_within_a_day",
                                "test_normal_user_stays_fixed_in_same_store",
                            ],
                        ),
                        (
                            "RenderTest",
                            &[
                                "test_kanji_numbers",
                                "test_longest_items_do_not_reach_footer",
                                "test_render_every_rank",
                            ],
                        ),
                        (
                            "TriggerTest",
                            &[
                                "test_bot_author_does_not_trigger",
                                "test_bot_fixer_blocked_guild_does_not_trigger",
                                "test_cooldown_blocks_repeat_and_same_image_after",
                                "test_dm_does_not_trigger",
                                "test_exempt_user_can_trigger_repeatedly",
                                "test_ja_guild_trigger_posts_result",
                                "test_no_trigger_phrase_no_post",
                                "test_non_ja_guild_does_not_trigger",
                                "test_webhook_does_not_trigger",
                            ],
                        ),
                        (
                            "PanelTest",
                            &[
                                "test_exempt_user_panel_is_not_cooldowned",
                                "test_panel_posts_publicly_then_cooldown_is_ephemeral",
                            ],
                        ),
                        (
                            "FormatWeightsTest",
                            &[
                                "test_each_format_rank_table_sums_to_100",
                                "test_format_boundaries",
                                "test_format_weights_sum_to_100",
                                "test_gaming_never_picks_suekyou",
                                "test_gaming_rank_boundaries",
                                "test_luxury_never_picks_zero_weight_ranks",
                                "test_luxury_rank_boundaries",
                                "test_spicy_rank_boundaries",
                            ],
                        ),
                        (
                            "FormatStorageTest",
                            &[
                                "test_draw_includes_a_format",
                                "test_legacy_record_without_format_is_normal",
                                "test_round_trip_preserves_format",
                                "test_seeded_draws_cover_all_formats",
                                "test_unknown_format_falls_back_to_normal",
                            ],
                        ),
                        (
                            "FormatDailyFixTest",
                            &[
                                "test_format_is_fixed_within_a_day",
                                "test_unlimited_user_redraws_format_too",
                            ],
                        ),
                        (
                            "RenderFormatTest",
                            &[
                                "test_luxury_header_differs_from_normal",
                                "test_render_every_format",
                            ],
                        ),
                        (
                            "RenderGamingTest",
                            &[
                                "test_gaming_renders_animated_gif",
                                "test_other_formats_stay_png",
                            ],
                        ),
                        (
                            "RegistryTest",
                            &[
                                "test_cog_module_loads",
                                "test_omikuji_is_registered_in_fortune_genre",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_omikuji");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_next_day_redraws",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_same_day_same_result",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_seeded_draw_is_deterministic",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_store_survives_reload",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "DailyFixTest",
                "test_users_are_independent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_next_day_redraws",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)", "tests.test_omikuji.DailyFixTest.test_next_day_redraws", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_next_day_redraws".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_next_day_redraws();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_next_day_redraws (tests.test_omikuji.DailyFixTest.test_next_day_redraws)", "tests.test_omikuji.DailyFixTest.test_next_day_redraws", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_same_day_same_result",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)", "tests.test_omikuji.DailyFixTest.test_same_day_same_result", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_same_day_same_result".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_same_day_same_result();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_same_day_same_result (tests.test_omikuji.DailyFixTest.test_same_day_same_result)", "tests.test_omikuji.DailyFixTest.test_same_day_same_result", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_seeded_draw_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)", "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_seeded_draw_is_deterministic();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_seeded_draw_is_deterministic (tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic)", "tests.test_omikuji.DailyFixTest.test_seeded_draw_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_store_survives_reload",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)", "tests.test_omikuji.DailyFixTest.test_store_survives_reload", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_store_survives_reload"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_store_survives_reload();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_store_survives_reload (tests.test_omikuji.DailyFixTest.test_store_survives_reload)", "tests.test_omikuji.DailyFixTest.test_store_survives_reload", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "DailyFixTest",
                        "test_users_are_independent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)", "tests.test_omikuji.DailyFixTest.test_users_are_independent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = DailyFixTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.DailyFixTest.test_users_are_independent"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_users_are_independent();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_users_are_independent (tests.test_omikuji.DailyFixTest.test_users_are_independent)", "tests.test_omikuji.DailyFixTest.test_users_are_independent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatDailyFixTest",
                "test_format_is_fixed_within_a_day",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatDailyFixTest",
                "test_unlimited_user_redraws_format_too",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatDailyFixTest",
                        "test_format_is_fixed_within_a_day",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)", "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatDailyFixTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_is_fixed_within_a_day();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_is_fixed_within_a_day (tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day)", "tests.test_omikuji.FormatDailyFixTest.test_format_is_fixed_within_a_day", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatDailyFixTest",
                        "test_unlimited_user_redraws_format_too",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)", "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatDailyFixTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unlimited_user_redraws_format_too();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unlimited_user_redraws_format_too (tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too)", "tests.test_omikuji.FormatDailyFixTest.test_unlimited_user_redraws_format_too", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_draw_includes_a_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_legacy_record_without_format_is_normal",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_round_trip_preserves_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_seeded_draws_cover_all_formats",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatStorageTest",
                "test_unknown_format_falls_back_to_normal",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_draw_includes_a_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)", "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_draw_includes_a_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_draw_includes_a_format (tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format)", "tests.test_omikuji.FormatStorageTest.test_draw_includes_a_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_legacy_record_without_format_is_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)", "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_legacy_record_without_format_is_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_legacy_record_without_format_is_normal (tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal)", "tests.test_omikuji.FormatStorageTest.test_legacy_record_without_format_is_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_round_trip_preserves_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)", "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_round_trip_preserves_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_round_trip_preserves_format (tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format)", "tests.test_omikuji.FormatStorageTest.test_round_trip_preserves_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_seeded_draws_cover_all_formats",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)", "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_seeded_draws_cover_all_formats();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_seeded_draws_cover_all_formats (tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats)", "tests.test_omikuji.FormatStorageTest.test_seeded_draws_cover_all_formats", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatStorageTest",
                        "test_unknown_format_falls_back_to_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)", "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatStorageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unknown_format_falls_back_to_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unknown_format_falls_back_to_normal (tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal)", "tests.test_omikuji.FormatStorageTest.test_unknown_format_falls_back_to_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_each_format_rank_table_sums_to_100",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_format_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_format_weights_sum_to_100",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_gaming_never_picks_suekyou",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_gaming_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_luxury_never_picks_zero_weight_ranks",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_luxury_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "FormatWeightsTest",
                "test_spicy_rank_boundaries",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_each_format_rank_table_sums_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)", "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_each_format_rank_table_sums_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_each_format_rank_table_sums_to_100 (tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100)", "tests.test_omikuji.FormatWeightsTest.test_each_format_rank_table_sums_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_format_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_format_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_format_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_boundaries (tests.test_omikuji.FormatWeightsTest.test_format_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_format_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_format_weights_sum_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)", "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_format_weights_sum_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_format_weights_sum_to_100 (tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100)", "tests.test_omikuji.FormatWeightsTest.test_format_weights_sum_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_gaming_never_picks_suekyou",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)", "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_never_picks_suekyou();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_never_picks_suekyou (tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou)", "tests.test_omikuji.FormatWeightsTest.test_gaming_never_picks_suekyou", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_gaming_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_gaming_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_luxury_never_picks_zero_weight_ranks",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)", "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_never_picks_zero_weight_ranks();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_never_picks_zero_weight_ranks (tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks)", "tests.test_omikuji.FormatWeightsTest.test_luxury_never_picks_zero_weight_ranks", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_luxury_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_luxury_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "FormatWeightsTest",
                        "test_spicy_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = FormatWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_spicy_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_spicy_rank_boundaries (tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries)", "tests.test_omikuji.FormatWeightsTest.test_spicy_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PanelTest",
                "test_exempt_user_panel_is_not_cooldowned",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PanelTest",
                "test_panel_posts_publicly_then_cooldown_is_ephemeral",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PanelTest",
                        "test_exempt_user_panel_is_not_cooldowned",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)", "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_exempt_user_panel_is_not_cooldowned(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_panel_is_not_cooldowned (tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned)", "tests.test_omikuji.PanelTest.test_exempt_user_panel_is_not_cooldowned", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PanelTest",
                        "test_panel_posts_publicly_then_cooldown_is_ephemeral",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)", "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_panel_posts_publicly_then_cooldown_is_ephemeral(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_panel_posts_publicly_then_cooldown_is_ephemeral (tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral)", "tests.test_omikuji.PanelTest.test_panel_posts_publicly_then_cooldown_is_ephemeral", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_all_ranks_have_full_pools",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_bad_ranks_have_no_contradictory_texts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_daikichi_has_no_negative_texts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "PoolCoverageTest",
                "test_text_lengths_fit_the_slip_layout",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_all_ranks_have_full_pools",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)", "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_all_ranks_have_full_pools();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_all_ranks_have_full_pools (tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools)", "tests.test_omikuji.PoolCoverageTest.test_all_ranks_have_full_pools", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_bad_ranks_have_no_contradictory_texts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)", "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_bad_ranks_have_no_contradictory_texts();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bad_ranks_have_no_contradictory_texts (tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts)", "tests.test_omikuji.PoolCoverageTest.test_bad_ranks_have_no_contradictory_texts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_daikichi_has_no_negative_texts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)", "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_daikichi_has_no_negative_texts();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_daikichi_has_no_negative_texts (tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts)", "tests.test_omikuji.PoolCoverageTest.test_daikichi_has_no_negative_texts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "PoolCoverageTest",
                        "test_text_lengths_fit_the_slip_layout",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)", "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PoolCoverageTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_text_lengths_fit_the_slip_layout();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_text_lengths_fit_the_slip_layout (tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout)", "tests.test_omikuji.PoolCoverageTest.test_text_lengths_fit_the_slip_layout", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RankWeightsTest",
                "test_rank_boundaries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RankWeightsTest",
                "test_weights_sum_to_100",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RankWeightsTest",
                        "test_rank_boundaries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)", "tests.test_omikuji.RankWeightsTest.test_rank_boundaries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RankWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RankWeightsTest.test_rank_boundaries".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_rank_boundaries();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_rank_boundaries (tests.test_omikuji.RankWeightsTest.test_rank_boundaries)", "tests.test_omikuji.RankWeightsTest.test_rank_boundaries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RankWeightsTest",
                        "test_weights_sum_to_100",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)", "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RankWeightsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_weights_sum_to_100();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_weights_sum_to_100 (tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100)", "tests.test_omikuji.RankWeightsTest.test_weights_sum_to_100", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RegistryTest",
                "test_cog_module_loads",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RegistryTest",
                "test_omikuji_is_registered_in_fortune_genre",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RegistryTest",
                        "test_cog_module_loads",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)", "tests.test_omikuji.RegistryTest.test_cog_module_loads", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RegistryTest.test_cog_module_loads".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_cog_module_loads();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_cog_module_loads (tests.test_omikuji.RegistryTest.test_cog_module_loads)", "tests.test_omikuji.RegistryTest.test_cog_module_loads", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RegistryTest",
                        "test_omikuji_is_registered_in_fortune_genre",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)", "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RegistryTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_omikuji_is_registered_in_fortune_genre();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_omikuji_is_registered_in_fortune_genre (tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre)", "tests.test_omikuji.RegistryTest.test_omikuji_is_registered_in_fortune_genre", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderFormatTest",
                "test_luxury_header_differs_from_normal",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderFormatTest",
                "test_render_every_format",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderFormatTest",
                        "test_luxury_header_differs_from_normal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)", "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_luxury_header_differs_from_normal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_luxury_header_differs_from_normal (tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal)", "tests.test_omikuji.RenderFormatTest.test_luxury_header_differs_from_normal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderFormatTest",
                        "test_render_every_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)", "tests.test_omikuji.RenderFormatTest.test_render_every_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderFormatTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderFormatTest.test_render_every_format"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_render_every_format();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_render_every_format (tests.test_omikuji.RenderFormatTest.test_render_every_format)", "tests.test_omikuji.RenderFormatTest.test_render_every_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderGamingTest",
                "test_gaming_renders_animated_gif",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderGamingTest",
                "test_other_formats_stay_png",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderGamingTest",
                        "test_gaming_renders_animated_gif",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)", "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderGamingTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gaming_renders_animated_gif();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gaming_renders_animated_gif (tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif)", "tests.test_omikuji.RenderGamingTest.test_gaming_renders_animated_gif", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderGamingTest",
                        "test_other_formats_stay_png",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)", "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderGamingTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_other_formats_stay_png();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_other_formats_stay_png (tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png)", "tests.test_omikuji.RenderGamingTest.test_other_formats_stay_png", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_kanji_numbers",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_longest_items_do_not_reach_footer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "RenderTest",
                "test_render_every_rank",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_kanji_numbers",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test(
                            "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                            "tests.test_omikuji.RenderTest.test_kanji_numbers",
                            "skip",
                            "",
                            &__ut_reason,
                            &[],
                            &[],
                        );
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_kanji_numbers".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_kanji_numbers();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test(
                            "test_kanji_numbers (tests.test_omikuji.RenderTest.test_kanji_numbers)",
                            "tests.test_omikuji.RenderTest.test_kanji_numbers",
                            __ut_outcome,
                            &__ut_body,
                            &__ut_skip_reason,
                            &__ut_sub,
                            &__ut_extra,
                        );
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_longest_items_do_not_reach_footer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)", "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_longest_items_do_not_reach_footer();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_longest_items_do_not_reach_footer (tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer)", "tests.test_omikuji.RenderTest.test_longest_items_do_not_reach_footer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "RenderTest",
                        "test_render_every_rank",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)", "tests.test_omikuji.RenderTest.test_render_every_rank", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RenderTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.RenderTest.test_render_every_rank".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_render_every_rank();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_render_every_rank (tests.test_omikuji.RenderTest.test_render_every_rank)", "tests.test_omikuji.RenderTest.test_render_every_rank", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_bot_author_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_bot_fixer_blocked_guild_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_cooldown_blocks_repeat_and_same_image_after",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_dm_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_exempt_user_can_trigger_repeatedly",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_ja_guild_trigger_posts_result",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_no_trigger_phrase_no_post",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_non_ja_guild_does_not_trigger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "TriggerTest",
                "test_webhook_does_not_trigger",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_bot_author_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_bot_author_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bot_author_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_author_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_bot_fixer_blocked_guild_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_bot_fixer_blocked_guild_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_bot_fixer_blocked_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_bot_fixer_blocked_guild_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_cooldown_blocks_repeat_and_same_image_after",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)", "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_cooldown_blocks_repeat_and_same_image_after(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_cooldown_blocks_repeat_and_same_image_after (tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after)", "tests.test_omikuji.TriggerTest.test_cooldown_blocks_repeat_and_same_image_after", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_dm_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_dm_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dm_does_not_trigger (tests.test_omikuji.TriggerTest.test_dm_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_dm_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_exempt_user_can_trigger_repeatedly",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)", "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_exempt_user_can_trigger_repeatedly(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_can_trigger_repeatedly (tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly)", "tests.test_omikuji.TriggerTest.test_exempt_user_can_trigger_repeatedly", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_ja_guild_trigger_posts_result",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)", "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_ja_guild_trigger_posts_result(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_ja_guild_trigger_posts_result (tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result)", "tests.test_omikuji.TriggerTest.test_ja_guild_trigger_posts_result", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_no_trigger_phrase_no_post",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)", "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_no_trigger_phrase_no_post(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_no_trigger_phrase_no_post (tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post)", "tests.test_omikuji.TriggerTest.test_no_trigger_phrase_no_post", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_non_ja_guild_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_non_ja_guild_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_non_ja_guild_does_not_trigger (tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_non_ja_guild_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "TriggerTest",
                        "test_webhook_does_not_trigger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TriggerTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_block_on(__xlate_catch_future(
                                __ut_case.test_webhook_does_not_trigger(),
                            ));
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs =
                            __xlate_block_on(__ut_case.__xlate_run_cleanups_async());
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_webhook_does_not_trigger (tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger)", "tests.test_omikuji.TriggerTest.test_webhook_does_not_trigger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_draws_vary",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_id_is_registered",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_exempt_user_is_never_fixed_within_a_day",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_omikuji",
                "UnlimitedUserTest",
                "test_normal_user_stays_fixed_in_same_store",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_draws_vary",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_exempt_draws_vary();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_draws_vary (tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_draws_vary", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_id_is_registered",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_exempt_id_is_registered();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_id_is_registered (tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_id_is_registered", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_exempt_user_is_never_fixed_within_a_day",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_exempt_user_is_never_fixed_within_a_day();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_exempt_user_is_never_fixed_within_a_day (tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day)", "tests.test_omikuji.UnlimitedUserTest.test_exempt_user_is_never_fixed_within_a_day", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_omikuji",
                        "UnlimitedUserTest",
                        "test_normal_user_stays_fixed_in_same_store",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)", "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = UnlimitedUserTest::new();
                        __ut_case.__base.test_id = "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_normal_user_stays_fixed_in_same_store();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_normal_user_stays_fixed_in_same_store (tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store)", "tests.test_omikuji.UnlimitedUserTest.test_normal_user_stays_fixed_in_same_store", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            let __ut_success = __ut_result.summary();
            if true {
                std::process::exit(
                    if __ut_result.tests_run == 0
                        && __ut_result.skipped == 0
                        && __ut_result.failures.is_empty()
                        && __ut_result.errors.is_empty()
                    {
                        5
                    } else if __ut_success {
                        0
                    } else {
                        1
                    },
                );
            }
            __XlateTestProgram {
                result: __XlateTestSummary {
                    success: __ut_success,
                    tests_run: __ut_result.tests_run,
                    failures: __ut_result.failures.len() as i64,
                    errors: __ut_result.errors.len() as i64,
                    skipped: __ut_result.skipped,
                },
            }
        };
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
