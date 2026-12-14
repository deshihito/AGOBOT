//! cogs/seizon.py（生存確認）のテスト（監査 #9）。
//!
//! DB API には触らず、一時エラー判定・称号計算・ストリーク更新・
//! ステータス判定の境界など、純粋／差し替え可能な部分を固定する。

use std::collections::HashMap;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateColor {
    pub value: i64,
}
impl __XlateColor {
    fn new(value: i64) -> Self {
        Self { value }
    }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self {
        Self {
            value: (r << 16) + (g << 8) + b,
        }
    }
    fn teal() -> Self {
        Self::new(0x1abc9c)
    }
    fn dark_teal() -> Self {
        Self::new(0x11806a)
    }
    fn green() -> Self {
        Self::new(0x2ecc71)
    }
    fn dark_green() -> Self {
        Self::new(0x1f8b4c)
    }
    fn blue() -> Self {
        Self::new(0x3498db)
    }
    fn dark_blue() -> Self {
        Self::new(0x206694)
    }
    fn purple() -> Self {
        Self::new(0x9b59b6)
    }
    fn dark_purple() -> Self {
        Self::new(0x71368a)
    }
    fn magenta() -> Self {
        Self::new(0xe91e63)
    }
    fn dark_magenta() -> Self {
        Self::new(0xad1457)
    }
    fn gold() -> Self {
        Self::new(0xf1c40f)
    }
    fn dark_gold() -> Self {
        Self::new(0xc27c0e)
    }
    fn orange() -> Self {
        Self::new(0xe67e22)
    }
    fn dark_orange() -> Self {
        Self::new(0xa84300)
    }
    fn red() -> Self {
        Self::new(0xe74c3c)
    }
    fn dark_red() -> Self {
        Self::new(0x992d22)
    }
    fn lighter_grey() -> Self {
        Self::new(0x95a5a6)
    }
    fn dark_grey() -> Self {
        Self::new(0x607d8b)
    }
    fn light_grey() -> Self {
        Self::new(0x979c9f)
    }
    fn darker_grey() -> Self {
        Self::new(0x546e7a)
    }
    fn og_blurple() -> Self {
        Self::new(0x7289da)
    }
    fn blurple() -> Self {
        Self::new(0x5865f2)
    }
    fn greyple() -> Self {
        Self::new(0x99aab5)
    }
    fn dark_theme() -> Self {
        Self::new(0x1a1a1e)
    }
    fn fuchsia() -> Self {
        Self::new(0xeb459e)
    }
    fn yellow() -> Self {
        Self::new(0xfee75c)
    }
    fn brand_green() -> Self {
        Self::new(0x57f287)
    }
    fn brand_red() -> Self {
        Self::new(0xed4245)
    }
    fn pink() -> Self {
        Self::new(0xeb459e)
    }
    fn default() -> Self {
        Self::new(0)
    }
    fn random() -> Self {
        Self::new(0)
    }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.value)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct __XlateEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<i64>,
    pub timestamp: Option<String>,
    pub footer: Option<serde_json::Value>,
    pub image: Option<serde_json::Value>,
    pub thumbnail: Option<serde_json::Value>,
    pub author: Option<serde_json::Value>,
    pub fields: Vec<serde_json::Value>,
}
impl __XlateEmbed {
    fn new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        color: Option<i64>,
        timestamp: Option<String>,
    ) -> Self {
        Self {
            title,
            description,
            url,
            color,
            timestamp,
            footer: None,
            image: None,
            thumbnail: None,
            author: None,
            fields: Vec::new(),
        }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields
            .push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index).max(0) as usize
        } else {
            (index as usize).min(self.fields.len())
        };
        self.fields.insert(
            i,
            serde_json::json!({ "inline": inline, "name": name, "value": value }),
        );
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        if i < self.fields.len() {
            self.fields.remove(i);
        }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self {
        self.fields.clear();
        self.clone()
    }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text {
            m.insert("text".to_string(), serde_json::Value::String(t));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self {
        self.image = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_thumbnail(&mut self, url: String) -> Self {
        self.thumbnail = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url {
            m.insert("url".to_string(), serde_json::Value::String(u));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer {
            m.insert("footer".to_string(), v.clone());
        }
        if let Some(v) = &self.image {
            m.insert("image".to_string(), v.clone());
        }
        if let Some(v) = &self.thumbnail {
            m.insert("thumbnail".to_string(), v.clone());
        }
        if let Some(v) = &self.author {
            m.insert("author".to_string(), v.clone());
        }
        if !self.fields.is_empty() {
            m.insert(
                "fields".to_string(),
                serde_json::Value::Array(self.fields.clone()),
            );
        }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color {
            m.insert("color".to_string(), serde_json::json!(c));
        }
        if let Some(t) = &self.timestamp {
            m.insert(
                "timestamp".to_string(),
                serde_json::Value::String(t.clone()),
            );
        }
        m.insert(
            "type".to_string(),
            serde_json::Value::String("rich".to_string()),
        );
        if let Some(d) = &self.description {
            if !d.is_empty() {
                m.insert(
                    "description".to_string(),
                    serde_json::Value::String(d.clone()),
                );
            }
        }
        if let Some(u) = &self.url {
            if !u.is_empty() {
                m.insert("url".to_string(), serde_json::Value::String(u.clone()));
            }
        }
        if let Some(t) = &self.title {
            if !t.is_empty() {
                m.insert("title".to_string(), serde_json::Value::String(t.clone()));
            }
        }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct __XlateSelectOption {
    pub label: String,
    pub value: String,
    pub description: Option<String>,
    pub emoji: Option<serde_json::Value>,
    pub default: bool,
}
impl __XlateSelectOption {
    fn new(
        label: String,
        value: String,
        description: Option<String>,
        emoji: Option<serde_json::Value>,
        default: bool,
    ) -> Self {
        Self {
            label,
            value,
            description,
            emoji,
            default,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert(
            "label".to_string(),
            serde_json::Value::String(self.label.clone()),
        );
        m.insert(
            "value".to_string(),
            serde_json::Value::String(self.value.clone()),
        );
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description {
            m.insert(
                "description".to_string(),
                serde_json::Value::String(d.clone()),
            );
        }
        if let Some(e) = &self.emoji {
            m.insert("emoji".to_string(), e.clone());
        }
        serde_json::Value::Object(m)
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateTimedelta {
    pub total_us: i128,
}
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    pub fn from_parts(
        days: i64,
        seconds: i64,
        microseconds: i64,
        milliseconds: i64,
        minutes: i64,
        hours: i64,
        weeks: i64,
    ) -> Self {
        Self {
            total_us: (weeks as i128) * 604_800_000_000
                + (days as i128) * 86_400_000_000
                + (hours as i128) * 3_600_000_000
                + (minutes as i128) * 60_000_000
                + (seconds as i128) * 1_000_000
                + (milliseconds as i128) * 1_000
                + (microseconds as i128),
        }
    }
    pub fn from_parts_f64(
        days: f64,
        seconds: f64,
        microseconds: f64,
        milliseconds: f64,
        minutes: f64,
        hours: f64,
        weeks: f64,
    ) -> Self {
        let total_us = weeks * 604_800_000_000.0
            + days * 86_400_000_000.0
            + hours * 3_600_000_000.0
            + minutes * 60_000_000.0
            + seconds * 1_000_000.0
            + milliseconds * 1_000.0
            + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 {
            __xlate_raise(
                "OverflowError",
                "days=999999999; seconds=0; microseconds=0".to_string(),
            );
        }
        Self {
            total_us: total_us.round_ties_even() as i128,
        }
    }
    pub fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    pub fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    pub fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    pub fn microseconds(&self) -> i64 {
        (self.total_us.rem_euclid(1_000_000)) as i64
    }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us + rhs.total_us,
        }
    }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us - rhs.total_us,
        }
    }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            total_us: -self.total_us,
        }
    }
}
impl std::fmt::Display for __XlateTimedelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.total_us.div_euclid(86_400_000_000);
        let rem = self.total_us.rem_euclid(86_400_000_000);
        let secs = rem / 1_000_000;
        let us = rem % 1_000_000;
        let hh = secs / 3600;
        let mm = (secs % 3600) / 60;
        let ss = secs % 60;
        if d != 0 {
            let unit = if d == 1 || d == -1 { "day" } else { "days" };
            if us != 0 {
                write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us)
            } else {
                write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss)
            }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateDate {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            __xlate_raise("ValueError", "date out of range".to_string());
        }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if day < 1 || day > dim {
            __xlate_raise("ValueError", "day is out of range for month".to_string());
        }
        Self { year, month, day }
    }
    pub fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    pub fn strftime(&self, fmt: &str) -> String {
        __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt)
    }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 {
            __xlate_raise("OverflowError", "date value out of range".to_string());
        }
        let z = ord + 305;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let y = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta {
        __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0)
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() + rhs.days())
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() - rhs.days())
    }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateTimezone {
    pub offset_min: i64,
}
impl __XlateTimezone {
    pub fn utc() -> Self {
        Self { offset_min: 0 }
    }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        microsecond: i64,
        tz: Option<__XlateTimezone>,
    ) -> Self {
        if !(0..24).contains(&hour)
            || !(0..60).contains(&minute)
            || !(0..60).contains(&second)
            || !(0..1_000_000).contains(&microsecond)
        {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn isoformat(&self) -> String {
        let base = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        );
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else {
            base
        };
        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };
                let a = off.abs();
                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }
            None => base,
        }
    }
    pub fn isoformat_sep_timespec(&self, sep: &str, timespec: &str) -> String {
        let time = match timespec {
            "hours" => format!("{:02}", self.hour),

            "minutes" => format!("{:02}:{:02}", self.hour, self.minute),

            "seconds" => format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second),

            "milliseconds" => format!(
                "{:02}:{:02}:{:02}.{:03}",
                self.hour,
                self.minute,
                self.second,
                self.microsecond / 1000
            ),

            "microseconds" => format!(
                "{:02}:{:02}:{:02}.{:06}",
                self.hour, self.minute, self.second, self.microsecond
            ),

            "auto" => {
                if self.microsecond != 0 {
                    format!(
                        "{:02}:{:02}:{:02}.{:06}",
                        self.hour, self.minute, self.second, self.microsecond
                    )
                } else {
                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
                }
            }

            _ => __xlate_raise(
                "ValueError",
                format!("Unknown timespec value: {}", timespec),
            ),
        };

        let base = format!(
            "{:04}-{:02}-{:02}{}{}",
            self.date.year, self.date.month, self.date.day, sep, time
        );

        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }

            None => base,
        }
    }

    pub fn date(&self) -> __XlateDate {
        self.date
    }
    pub fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    pub fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
        let off = tz.map(|t| t.offset_min).unwrap_or(0);
        let total = ts + (off * 60) as f64;
        let days = total.div_euclid(86400.0) as i64;
        let rem = total.rem_euclid(86400.0);
        let date = __XlateDate::from_ordinal(days + 719163);
        let hour = (rem / 3600.0) as i64;
        let minute = ((rem % 3600.0) / 60.0) as i64;
        let second = (rem % 60.0) as i64;
        let microsecond = ((rem.fract()) * 1_000_000.0).round() as i64 % 1_000_000;
        Self {
            date,
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
        let bad =
            || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 {
            bad();
        }
        let year: i64 = dp[0].parse().unwrap_or_else(|_| bad());
        let month: i64 = dp[1].parse().unwrap_or_else(|_| bad());
        let day: i64 = dp[2].parse().unwrap_or_else(|_| bad());
        let (mut hour, mut minute, mut second, mut microsecond) = (0i64, 0i64, 0i64, 0i64);
        let mut offset_min: Option<i64> = None;
        if let Some(rest) = rest {
            let mut time_part = rest;
            if let Some(stripped) = time_part.strip_suffix('Z') {
                offset_min = Some(0);
                time_part = stripped;
            } else if let Some(pos) = time_part.rfind(|c| c == '+' || c == '-') {
                if pos > 0 {
                    let (tp, off) = time_part.split_at(pos);
                    let sign = if off.starts_with('-') { -1 } else { 1 };
                    let off = &off[1..];
                    let parts: Vec<&str> = off.split(':').collect();
                    let oh: i64 = parts[0].parse().unwrap_or_else(|_| bad());
                    let om: i64 = if parts.len() > 1 {
                        parts[1].parse().unwrap_or_else(|_| bad())
                    } else {
                        0
                    };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 {
                bad();
            }
            hour = tp[0].parse().unwrap_or_else(|_| bad());
            minute = tp[1].parse().unwrap_or_else(|_| bad());
            if tp.len() == 3 {
                let (sec, frac) = match tp[2].split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (tp[2], None),
                };
                second = sec.parse().unwrap_or_else(|_| bad());
                if let Some(frac) = frac {
                    let mut f = frac.to_string();
                    while f.len() < 6 {
                        f.push('0');
                    }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min,
        }
    }
    pub fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    pub fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    pub fn strftime(&self, fmt: &str) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('Y') => out.push_str(&format!("{:04}", self.date.year)),
                Some('m') => out.push_str(&format!("{:02}", self.date.month)),
                Some('d') => out.push_str(&format!("{:02}", self.date.day)),
                Some('H') => out.push_str(&format!("{:02}", self.hour)),
                Some('M') => out.push_str(&format!("{:02}", self.minute)),
                Some('S') => out.push_str(&format!("{:02}", self.second)),
                Some('f') => out.push_str(&format!("{:06}", self.microsecond)),
                Some('z') => {
                    if let Some(off) = self.offset_min {
                        let sign = if off < 0 { '-' } else { '+' };
                        let a = off.abs();
                        out.push_str(&format!("{}{:02}{:02}", sign, a / 60, a % 60));
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        }
        out
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn add(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() + rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        let diff_us = ((self.timestamp() - rhs.timestamp()) * 1_000_000.0).round() as i128;
        __XlateTimedelta { total_us: diff_us }
    }
}
impl std::ops::Add<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self + rhs
    }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self - rhs
    }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        *self - rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        self - *rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        *self - *rhs
    }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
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

// import types (SimpleNamespace mapped)

// import unittest (mapped)

// import datetime (mapped)

// from unittest.mock import AsyncMock (mapped)

// project import `core.game.seizon.cog` resolved via crate::

pub use crate::core::game::seizon::cog::_is_gateway_html_error;
pub use crate::core::game::seizon::cog::_is_transient_error;
pub use crate::core::game::seizon::cog::_parse_ts;
pub use crate::core::game::seizon::cog::altitude_band;
pub use crate::core::game::seizon::cog::hours_until_crash;
// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): FujoSurvival, altitude_boost, compute_altitude (tests/test_seizon.py:13:0)

pub fn __data_JST() -> __XlateTimezone {
    static DATA: std::sync::OnceLock<__XlateTimezone> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| crate::core::game::seizon::cog::__data_JST())
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _HtmlError {
    pub message: String,
}
impl _HtmlError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for _HtmlError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _ApiUnavailableError {
    pub message: String,
}
impl _ApiUnavailableError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for _ApiUnavailableError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: return type of `_named_exception` cannot be determined uniquely from its return statements (tests/test_seizon.py:28:0)

pub struct TransientErrorTests {
    pub __base: __XlateTestCase,
}
impl TransientErrorTests {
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
                        "test_api_unavailable_code_is_transient" => __xlate_catch(|| {
                            self.test_api_unavailable_code_is_transient();
                        }),
                        "test_gateway_html_error" => __xlate_catch(|| {
                            self.test_gateway_html_error();
                        }),
                        "test_gateway_html_in_details" => __xlate_catch(|| {
                            self.test_gateway_html_in_details();
                        }),
                        "test_plain_error_is_not_gateway_html" => __xlate_catch(|| {
                            self.test_plain_error_is_not_gateway_html();
                        }),
                        "test_transient_by_class_name" => __xlate_catch(|| {
                            self.test_transient_by_class_name();
                        }),
                        "test_transient_by_message_fallback" => __xlate_catch(|| {
                            self.test_transient_by_message_fallback();
                        }),
                        "test_permanent_error_is_not_transient" => __xlate_catch(|| {
                            self.test_permanent_error_is_not_transient();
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
    pub fn test_api_unavailable_code_is_transient(&mut self) {
        __xlate_assert_true(
            __XlatePyVal::Bool((_is_transient_error(_ApiUnavailableError::new("db pool")))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_gateway_html_error(&mut self) {
        let mut exc = _HtmlError::new("<html><title>cloudflare</title> 400 Bad Request</html>", ());
        __xlate_assert_true(
            __XlatePyVal::Bool((_is_gateway_html_error(exc))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((_is_transient_error(exc))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_gateway_html_in_details(&mut self) {
        let mut exc = _HtmlError::new("JSON could not be generated", "<html>error</html>");
        __xlate_assert_true(
            __XlatePyVal::Bool((_is_gateway_html_error(exc))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_plain_error_is_not_gateway_html(&mut self) {
        __xlate_assert_false(
            __XlatePyVal::Bool((_is_gateway_html_error(ValueError("nope")))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_transient_by_class_name(&mut self) {
        for name in {
            let __t = ((
                "ConnectionTerminated".to_string(),
                "ConnectError".to_string(),
                "ReadTimeout".to_string(),
                "PoolTimeout".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        } {
            __xlate_assert_true(
                __XlatePyVal::Bool(
                    (_is_transient_error(_named_exception(name, "boom".to_string()))),
                ),
                self.__base.long_message,
                Some(format!("{}", name)),
            );
        }
    }
    pub fn test_transient_by_message_fallback(&mut self) {
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (_is_transient_error(Exception("stream error: connection reset by peer"))),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (_is_transient_error(Exception("RemoteProtocolError: Server disconnected"))),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_permanent_error_is_not_transient(&mut self) {
        __xlate_assert_false(
            __XlatePyVal::Bool((_is_transient_error(ValueError("invalid input")))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((_is_transient_error(KeyError("user_id")))),
            self.__base.long_message,
            None,
        );
    }
}

pub struct ParseTsTests {
    pub __base: __XlateTestCase,
}
impl ParseTsTests {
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
                        "test_z_suffix_and_naive" => __xlate_catch(|| {
                            self.test_z_suffix_and_naive();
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
    pub fn test_z_suffix_and_naive(&mut self) {
        let mut dt = _parse_ts("2026-01-02T03:04:05Z".to_string());
        __xlate_assert_eq(
            match &(dt.tzinfo) {
                Some(__pyv_2) => {
                    __XlatePyVal::Repr(format!("{:?}", (__pyv_2)), "timezone".to_string())
                }
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Repr(
                format!("{:?}", (__XlateTimezone::utc())),
                "timezone".to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((dt.hour) as i128),
                __XlatePyVal::Int((dt.minute) as i128),
            ]),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((3) as i128),
                __XlatePyVal::Int((4) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        let mut naive = _parse_ts("2026-01-02T03:04:05".to_string());
        __xlate_assert_eq(
            match &(naive.tzinfo) {
                Some(__pyv_4) => {
                    __XlatePyVal::Repr(format!("{:?}", (__pyv_4)), "timezone".to_string())
                }
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Repr(
                format!("{:?}", (__XlateTimezone::utc())),
                "timezone".to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub fn _cog(users: &Value) -> crate::cogs::game::FujoSurvival {
    let mut cog = crate::core::game::seizon::cog::FujoSurvival::__xlate_placeholder();
    cog.bot = __XlateNamespace::new(vec![("get_user".to_string(), serde_json::Value::Null)]);
    cog.users = if __xlate_value_compare("is-not", &(users).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) {
        (users).clone()
    } else {
        serde_json::Value::Object(vec![].into_iter().collect())
    };
    cog.users_loaded = true;
    cog._last_record = serde_json::Value::Object(vec![].into_iter().collect());
    cog._bg_tasks = std::collections::HashSet::new();
    cog
}

pub fn _record(ts: __XlateDatetime, signal: String) -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("detected_at").to_string(),
                serde_json::to_value(&(ts.isoformat())).unwrap(),
            ),
            (
                ("signal_type").to_string(),
                serde_json::to_value(&(signal)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub struct CalculateTitleTests {
    pub __base: __XlateTestCase,
    pub cog: Option<Value>,
    pub noon: __XlateDatetime,
}
impl CalculateTitleTests {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            cog: None,
            noon: __XlateDatetime::from_timestamp(0.0, None),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            cog: None,
            noon: __XlateDatetime::from_timestamp(0.0, None),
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
                        "test_few_records_is_general_survivor" => __xlate_catch(|| {
                            self.test_few_records_is_general_survivor();
                        }),
                        "test_night_owl" => __xlate_catch(|| {
                            self.test_night_owl();
                        }),
                        "test_voice_heavy" => __xlate_catch(|| {
                            self.test_voice_heavy();
                        }),
                        "test_message_heavy" => __xlate_catch(|| {
                            self.test_message_heavy();
                        }),
                        "test_presence_only_is_rom" => __xlate_catch(|| {
                            self.test_presence_only_is_rom();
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
        self.cog = Some(
            serde_json::to_value(
                &(_cog({
                    let _ = (());
                    &serde_json::Value::Null
                })),
            )
            .unwrap(),
        );
        self.noon = __XlateDatetime::new(2026, 1, 5, 12, 0, 0, 0, Some(__data_JST()));
    }
    pub fn test_few_records_is_general_survivor(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_night_owl(&mut self) {
        let mut night = __XlateDatetime::new(2026, 1, 5, 2, 0, 0, 0, Some(__data_JST()));
        let mut records = (0..10)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| _record(night, "PRESENCE".to_string()))
            .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_voice_heavy(&mut self) {
        let mut records = ((0..5)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| _record(self.noon, "VOICE".to_string()))
            .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            ((0..5)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| _record(self.noon, "PRESENCE".to_string()))
                .collect::<Vec<_>>())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_message_heavy(&mut self) {
        let mut records = ((0..5)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| _record(self.noon, "MESSAGE".to_string()))
            .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            ((0..5)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| _record(self.noon, "PRESENCE".to_string()))
                .collect::<Vec<_>>())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_presence_only_is_rom(&mut self) {
        let mut records = (0..10)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| _record(self.noon, "PRESENCE".to_string()))
            .collect::<Vec<_>>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct StreakUpdateTests {
    pub __base: __XlateTestCase,
}
impl StreakUpdateTests {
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
                        "_run" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self._run(todo!("UNIMPLEMENTED: cleanup method argument"))).await;
                            });
                        }),
                        "test_first_activity_starts_streak" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_first_activity_starts_streak()).await;
                            });
                        }),
                        "test_yesterday_continues_streak" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_yesterday_continues_streak()).await;
                            });
                        }),
                        "test_gap_resets_streak" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gap_resets_streak()).await;
                            });
                        }),
                        "test_freeze_covers_one_day_gap_and_is_consumed" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_freeze_covers_one_day_gap_and_is_consumed()).await;
                            });
                        }),
                        "test_same_day_keeps_streak_and_clears_pester" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_same_day_keeps_streak_and_clears_pester()).await;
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
                        "_run" => {
                            __xlate_catch_future(async {
                                (self._run(todo!("UNIMPLEMENTED: cleanup method argument"))).await;
                            })
                            .await
                        }
                        "test_first_activity_starts_streak" => {
                            __xlate_catch_future(async {
                                (self.test_first_activity_starts_streak()).await;
                            })
                            .await
                        }
                        "test_yesterday_continues_streak" => {
                            __xlate_catch_future(async {
                                (self.test_yesterday_continues_streak()).await;
                            })
                            .await
                        }
                        "test_gap_resets_streak" => {
                            __xlate_catch_future(async {
                                (self.test_gap_resets_streak()).await;
                            })
                            .await
                        }
                        "test_freeze_covers_one_day_gap_and_is_consumed" => {
                            __xlate_catch_future(async {
                                (self.test_freeze_covers_one_day_gap_and_is_consumed()).await;
                            })
                            .await
                        }
                        "test_same_day_keeps_streak_and_clears_pester" => {
                            __xlate_catch_future(async {
                                (self.test_same_day_keeps_streak_and_clears_pester()).await;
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
    pub async fn _run(&mut self, user_row: &Value) -> (Value, Vec<String>) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (7).to_string(),
                    (serde_json::to_value(&(user_row)).unwrap_or(serde_json::Value::Null)).clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        cog._insert_activity_with_retry = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::Bool((true)));
            __mock
        };
        let mut updates = vec![];
        // UNIMPLEMENTED: function `fake_update` has unannotated parameter(s): user_id, values (tests/test_seizon.py:117:8)
        cog._update_user = fake_update;
        let mut now = __XlateDatetime::now(Some(__XlateTimezone::utc()));
        (cog._record_activity_async(7, "MESSAGE".to_string(), "online".to_string(), now)).await;
        (
            (cog.users)
                .get(&7)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", 7)))
                .clone(),
            updates,
        )
    }
    pub async fn test_first_activity_starts_streak(&mut self) {
        let (mut user, _) = (self._run(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("streak_count").to_string(),
                        serde_json::to_value(&(0)).unwrap(),
                    ),
                    (
                        ("is_frozen").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("last_streak_date").to_string(),
                        serde_json::to_value(&(())).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("streak_count").to_string()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("last_streak_date").to_string()),
            ),
            __XlatePyVal::Str((crate::core::game::seizon::cog::_today().isoformat()).to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_yesterday_continues_streak(&mut self) {
        let mut today = crate::core::game::seizon::cog::_today();
        let (mut user, _) = (self._run(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("streak_count").to_string(),
                        serde_json::to_value(&(3)).unwrap(),
                    ),
                    (
                        ("is_frozen").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("last_streak_date").to_string(),
                        serde_json::to_value(
                            &(((today) - (__XlateTimedelta::from_parts(1, 0, 0, 0, 0, 0, 0)))
                                .isoformat()),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("streak_count").to_string()),
            ),
            __XlatePyVal::Int((4) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gap_resets_streak(&mut self) {
        let mut today = crate::core::game::seizon::cog::_today();
        let (mut user, _) = (self._run(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("streak_count").to_string(),
                        serde_json::to_value(&(9)).unwrap(),
                    ),
                    (
                        ("is_frozen").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("last_streak_date").to_string(),
                        serde_json::to_value(
                            &(((today) - (__XlateTimedelta::from_parts(3, 0, 0, 0, 0, 0, 0)))
                                .isoformat()),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("streak_count").to_string()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_freeze_covers_one_day_gap_and_is_consumed(&mut self) {
        let mut today = crate::core::game::seizon::cog::_today();
        let (mut user, _) = (self._run(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("streak_count").to_string(),
                        serde_json::to_value(&(5)).unwrap(),
                    ),
                    (
                        ("is_frozen").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("last_streak_date").to_string(),
                        serde_json::to_value(
                            &(((today) - (__XlateTimedelta::from_parts(2, 0, 0, 0, 0, 0, 0)))
                                .isoformat()),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("streak_count").to_string()),
            ),
            __XlatePyVal::Int((6) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("is_frozen").to_string()),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_same_day_keeps_streak_and_clears_pester(&mut self) {
        let mut today = crate::core::game::seizon::cog::_today();
        let (mut user, mut updates) = (self._run(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("streak_count").to_string(),
                        serde_json::to_value(&(2)).unwrap(),
                    ),
                    (
                        ("is_frozen").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("last_streak_date").to_string(),
                        serde_json::to_value(&(today.isoformat())).unwrap(),
                    ),
                    (
                        ("last_pester_level").to_string(),
                        serde_json::to_value(&(2)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        ))
        .await;
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("streak_count").to_string()),
            ),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(user)),
                __XlatePyVal::Str(("last_pester_level").to_string()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_builtin(
                "any",
                vec![__XlatePyVal::List(
                    ((updates
                        .iter()
                        .cloned()
                        .map(|u| u.get("last_pester_level") == 0))
                    .collect::<Vec<_>>())
                    .iter()
                    .map(|__pyv_7| __XlatePyVal::Bool(*(__pyv_7)))
                    .collect(),
                )],
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub struct RecordActivityGateTests {
    pub __base: __XlateTestCase,
}
impl RecordActivityGateTests {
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
                        "test_unregistered_user_is_ignored" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_unregistered_user_is_ignored()).await;
                            });
                        }),
                        "test_throttled_within_interval" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_throttled_within_interval()).await;
                            });
                        }),
                        "test_registered_user_is_spawned" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_registered_user_is_spawned()).await;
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
                        "test_unregistered_user_is_ignored" => {
                            __xlate_catch_future(async {
                                (self.test_unregistered_user_is_ignored()).await;
                            })
                            .await
                        }
                        "test_throttled_within_interval" => {
                            __xlate_catch_future(async {
                                (self.test_throttled_within_interval()).await;
                            })
                            .await
                        }
                        "test_registered_user_is_spawned" => {
                            __xlate_catch_future(async {
                                (self.test_registered_user_is_spawned()).await;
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
    pub async fn test_unregistered_user_is_ignored(&mut self) {
        let mut cog = _cog(&(serde_json::Value::Object(vec![].into_iter().collect())));
        let mut spawned = vec![];
        cog._spawn = spawned.append;
        (cog.record_activity(123, "MESSAGE".to_string(), "online".to_string())).await;
        {
            let __v = &(spawned);
            if !__v.is_empty() {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "list is not empty".to_string(),
                    None,
                );
            }
        };
    }
    pub async fn test_throttled_within_interval(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (5).to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        cog._last_record
            .insert(5, __XlateDatetime::now(Some(__XlateTimezone::utc())));
        let mut spawned = vec![];
        cog._spawn = spawned.append;
        (cog.record_activity(5, "MESSAGE".to_string(), "online".to_string())).await;
        {
            let __v = &(spawned);
            if !__v.is_empty() {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "list is not empty".to_string(),
                    None,
                );
            }
        };
    }
    pub async fn test_registered_user_is_spawned(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (5).to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        let mut spawned = vec![];
        cog._spawn = spawned.append;
        (cog.record_activity(5, "VOICE".to_string(), "online".to_string())).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((spawned).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_index(&(spawned), 0 as i64).close();
    }
}

pub struct StatusEmbedTests {
    pub __base: __XlateTestCase,
}
impl StatusEmbedTests {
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
                        "_embed_for_age_hours" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self._embed_for_age_hours(todo!(
                                    "UNIMPLEMENTED: cleanup method argument"
                                )))
                                .await;
                            });
                        }),
                        "test_status_thresholds" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_status_thresholds()).await;
                            });
                        }),
                        "test_unregistered_returns_none" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_unregistered_returns_none()).await;
                            });
                        }),
                        "test_no_activity_yet" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_no_activity_yet()).await;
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
                        "_embed_for_age_hours" => {
                            __xlate_catch_future(async {
                                (self._embed_for_age_hours(todo!(
                                    "UNIMPLEMENTED: cleanup method argument"
                                )))
                                .await;
                            })
                            .await
                        }
                        "test_status_thresholds" => {
                            __xlate_catch_future(async {
                                (self.test_status_thresholds()).await;
                            })
                            .await
                        }
                        "test_unregistered_returns_none" => {
                            __xlate_catch_future(async {
                                (self.test_unregistered_returns_none()).await;
                            })
                            .await
                        }
                        "test_no_activity_yet" => {
                            __xlate_catch_future(async {
                                (self.test_no_activity_yet()).await;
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
    pub async fn _embed_for_age_hours<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_embed_for_age_hours` has unannotated parameter `hours`")
    }
    pub async fn test_status_thresholds(&mut self) {
        let mut cases = vec![
            (1, "良好".to_string()),
            (24, "注意".to_string()),
            (100, "警戒".to_string()),
            (300, "霊体化".to_string()),
            (1000, "化石化".to_string()),
        ];
        for (hours, label) in cases {
            let mut embed = (self._embed_for_age_hours(hours)).await;
            let mut fields = embed
                .fields
                .iter()
                .map(|f| {
                    (
                        ((*f).get("name").cloned().unwrap_or(serde_json::Value::Null)).clone(),
                        ((*f)
                            .get("value")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null))
                        .clone(),
                    )
                })
                .collect::<std::collections::HashMap<_, _>>();
            __xlate_assert_eq(
                __xlate_py_from_json(
                    &((fields)
                        .get("判定")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "判定")))
                        .clone()),
                ),
                __XlatePyVal::Str((label).to_string()),
                self.__base.long_message,
                Some(format!("{}", format!("{}h", hours))),
            );
        }
    }
    pub async fn test_unregistered_returns_none(&mut self) {
        let mut cog = _cog(&(serde_json::Value::Object(vec![].into_iter().collect())));
        let mut target = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(8)).unwrap()),
            (
                "display_name".to_string(),
                serde_json::to_value(&("未登録")).unwrap(),
            ),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@8>")).unwrap(),
            ),
            (
                "display_avatar".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "url".to_string(),
                        serde_json::to_value(&("")).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        {
            let __v = match &((cog.status_embed_for(target)).await) {
                Some(__pyv_17) => {
                    let __pyo_18 = (__pyv_17);
                    __XlatePyVal::Object(
                        format!("{:?}", __pyo_18),
                        "Embed".to_string(),
                        vec![
                            (
                                "title".to_string(),
                                match (&__pyo_18.title) {
                                    Some(__pyv_19) => __XlatePyVal::Str((__pyv_19).to_string()),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "description".to_string(),
                                match (&__pyo_18.description) {
                                    Some(__pyv_20) => __XlatePyVal::Str((__pyv_20).to_string()),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "url".to_string(),
                                match (&__pyo_18.url) {
                                    Some(__pyv_21) => __XlatePyVal::Str((__pyv_21).to_string()),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "timestamp".to_string(),
                                match (&__pyo_18.timestamp) {
                                    Some(__pyv_22) => __XlatePyVal::Str((__pyv_22).to_string()),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "color".to_string(),
                                match __pyo_18.color {
                                    Some(__c) => __XlatePyVal::Object(
                                        format!("#{:06x}", __c),
                                        "Colour".to_string(),
                                        vec![("value".to_string(), __XlatePyVal::Int(__c as i128))],
                                        vec!["Colour".to_string(), "Color".to_string()],
                                    ),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            (
                                "colour".to_string(),
                                match __pyo_18.color {
                                    Some(__c) => __XlatePyVal::Object(
                                        format!("#{:06x}", __c),
                                        "Colour".to_string(),
                                        vec![("value".to_string(), __XlatePyVal::Int(__c as i128))],
                                        vec!["Colour".to_string(), "Color".to_string()],
                                    ),
                                    None => __XlatePyVal::Null,
                                },
                            ),
                            ("type".to_string(), __XlatePyVal::Str("rich".to_string())),
                            (
                                "footer".to_string(),
                                __XlatePyVal::Object(
                                    "EmbedProxy()".to_string(),
                                    "EmbedProxy".to_string(),
                                    vec![
                                        (
                                            "text".to_string(),
                                            match &__pyo_18.footer {
                                                Some(__m) => __xlate_py_from_json(
                                                    __m.get("text")
                                                        .unwrap_or(&serde_json::Value::Null),
                                                ),
                                                None => __XlatePyVal::Null,
                                            },
                                        ),
                                        (
                                            "icon_url".to_string(),
                                            match &__pyo_18.footer {
                                                Some(__m) => __xlate_py_from_json(
                                                    __m.get("icon_url")
                                                        .unwrap_or(&serde_json::Value::Null),
                                                ),
                                                None => __XlatePyVal::Null,
                                            },
                                        ),
                                    ],
                                    vec!["EmbedProxy".to_string()],
                                ),
                            ),
                            (
                                "author".to_string(),
                                __XlatePyVal::Object(
                                    "EmbedProxy()".to_string(),
                                    "EmbedProxy".to_string(),
                                    vec![
                                        (
                                            "name".to_string(),
                                            match &__pyo_18.author {
                                                Some(__m) => __xlate_py_from_json(
                                                    __m.get("name")
                                                        .unwrap_or(&serde_json::Value::Null),
                                                ),
                                                None => __XlatePyVal::Null,
                                            },
                                        ),
                                        (
                                            "url".to_string(),
                                            match &__pyo_18.author {
                                                Some(__m) => __xlate_py_from_json(
                                                    __m.get("url")
                                                        .unwrap_or(&serde_json::Value::Null),
                                                ),
                                                None => __XlatePyVal::Null,
                                            },
                                        ),
                                        (
                                            "icon_url".to_string(),
                                            match &__pyo_18.author {
                                                Some(__m) => __xlate_py_from_json(
                                                    __m.get("icon_url")
                                                        .unwrap_or(&serde_json::Value::Null),
                                                ),
                                                None => __XlatePyVal::Null,
                                            },
                                        ),
                                    ],
                                    vec!["EmbedProxy".to_string()],
                                ),
                            ),
                            (
                                "image".to_string(),
                                __XlatePyVal::Object(
                                    "EmbedProxy()".to_string(),
                                    "EmbedProxy".to_string(),
                                    vec![(
                                        "url".to_string(),
                                        match &__pyo_18.image {
                                            Some(__m) => __xlate_py_from_json(
                                                __m.get("url").unwrap_or(&serde_json::Value::Null),
                                            ),
                                            None => __XlatePyVal::Null,
                                        },
                                    )],
                                    vec!["EmbedProxy".to_string()],
                                ),
                            ),
                            (
                                "thumbnail".to_string(),
                                __XlatePyVal::Object(
                                    "EmbedProxy()".to_string(),
                                    "EmbedProxy".to_string(),
                                    vec![(
                                        "url".to_string(),
                                        match &__pyo_18.thumbnail {
                                            Some(__m) => __xlate_py_from_json(
                                                __m.get("url").unwrap_or(&serde_json::Value::Null),
                                            ),
                                            None => __XlatePyVal::Null,
                                        },
                                    )],
                                    vec!["EmbedProxy".to_string()],
                                ),
                            ),
                            (
                                "fields".to_string(),
                                __XlatePyVal::List(
                                    __pyo_18
                                        .fields
                                        .iter()
                                        .map(|__f| {
                                            __XlatePyVal::Object(
                                                "EmbedProxy()".to_string(),
                                                "EmbedProxy".to_string(),
                                                vec![
                                                    (
                                                        "name".to_string(),
                                                        __xlate_py_from_json(
                                                            __f.get("name").unwrap_or(
                                                                &serde_json::Value::Null,
                                                            ),
                                                        ),
                                                    ),
                                                    (
                                                        "value".to_string(),
                                                        __xlate_py_from_json(
                                                            __f.get("value").unwrap_or(
                                                                &serde_json::Value::Null,
                                                            ),
                                                        ),
                                                    ),
                                                    (
                                                        "inline".to_string(),
                                                        __xlate_py_from_json(
                                                            __f.get("inline").unwrap_or(
                                                                &serde_json::Value::Bool(true),
                                                            ),
                                                        ),
                                                    ),
                                                ],
                                                vec!["EmbedProxy".to_string()],
                                            )
                                        })
                                        .collect(),
                                ),
                            ),
                            (
                                "__xlate_dict".to_string(),
                                __xlate_py_from_json(&__pyo_18.to_dict()),
                            ),
                        ],
                        vec!["Embed".to_string()],
                    )
                }
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
    }
    pub async fn test_no_activity_yet(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (7).to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        cog._latest_activity = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::Null);
            __mock
        };
        let mut target = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "display_name".to_string(),
                serde_json::to_value(&("誰か")).unwrap(),
            ),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
            (
                "display_avatar".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "url".to_string(),
                        serde_json::to_value(&("")).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        let mut embed = (cog.status_embed_for(target)).await;
        __xlate_assert_eq(
            match &(embed.title) {
                Some(__pyv_24) => __XlatePyVal::Str((__pyv_24).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(("データなし").to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct AltitudeModelTests {
    pub __base: __XlateTestCase,
    pub now: __XlateDatetime,
}
impl AltitudeModelTests {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            now: __XlateDatetime::from_timestamp(0.0, None),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            now: __XlateDatetime::from_timestamp(0.0, None),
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
                        "test_single_detection_gives_full_boost" => __xlate_catch(|| {
                            self.test_single_detection_gives_full_boost();
                        }),
                        "test_signal_weights_order" => __xlate_catch(|| {
                            self.test_signal_weights_order();
                        }),
                        "test_decays_with_half_life" => __xlate_catch(|| {
                            self.test_decays_with_half_life();
                        }),
                        "test_long_inactivity_approaches_zero" => __xlate_catch(|| {
                            self.test_long_inactivity_approaches_zero();
                        }),
                        "test_future_records_ignored" => __xlate_catch(|| {
                            self.test_future_records_ignored();
                        }),
                        "test_accumulates_multiple_events" => __xlate_catch(|| {
                            self.test_accumulates_multiple_events();
                        }),
                        "test_band_labels" => __xlate_catch(|| {
                            self.test_band_labels();
                        }),
                        "test_hours_until_crash" => __xlate_catch(|| {
                            self.test_hours_until_crash();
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
        self.now = __XlateDatetime::new(2026, 1, 15, 12, 0, 0, 0, Some(__XlateTimezone::utc()));
    }
    pub fn test_single_detection_gives_full_boost(&mut self) {
        __xlate_assert_almost_eq(
            __XlatePyVal::Float(
                (compute_altitude(vec![_record(self.now, "MESSAGE".to_string())], self.now)),
            ),
            __XlatePyVal::Float((90.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_almost_eq(
            __XlatePyVal::Float(
                (compute_altitude(vec![_record(self.now, "VOICE".to_string())], self.now)),
            ),
            __XlatePyVal::Float((120.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_almost_eq(
            __XlatePyVal::Float(
                (compute_altitude(vec![_record(self.now, "PRESENCE".to_string())], self.now)),
            ),
            __XlatePyVal::Float((30.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_signal_weights_order(&mut self) {
        __xlate_assert_cmp(
            __XlatePyVal::Float((altitude_boost("VOICE"))),
            __XlatePyVal::Float((altitude_boost("MESSAGE"))),
            "greater",
            self.__base.long_message,
            None,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Float((altitude_boost("MESSAGE"))),
            __XlatePyVal::Float((altitude_boost("PRESENCE"))),
            "greater",
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float((altitude_boost("COMMAND"))),
            __XlatePyVal::Float((crate::core::game::seizon::cog::ALTITUDE_DEFAULT_BOOST)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float((altitude_boost(()))),
            __XlatePyVal::Float((crate::core::game::seizon::cog::ALTITUDE_DEFAULT_BOOST)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_decays_with_half_life(&mut self) {
        let mut rec = vec![_record(
            ((self.now)
                - (__XlateTimedelta::from_parts_f64(
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (crate::core::game::seizon::cog::ALTITUDE_HALF_LIFE_HOURS as f64),
                    (0 as f64),
                ))),
            "VOICE".to_string(),
        )];
        __xlate_assert_almost_eq(
            __XlatePyVal::Float((compute_altitude(rec, self.now))),
            __XlatePyVal::Float((60.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        let mut rec2 = vec![_record(
            ((self.now)
                - (__XlateTimedelta::from_parts_f64(
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (0 as f64),
                    (crate::core::game::seizon::cog::ALTITUDE_HALF_LIFE_HOURS * 2.0 as f64),
                    (0 as f64),
                ))),
            "VOICE".to_string(),
        )];
        __xlate_assert_almost_eq(
            __XlatePyVal::Float((compute_altitude(rec2, self.now))),
            __XlatePyVal::Float((30.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_long_inactivity_approaches_zero(&mut self) {
        let mut rec = vec![_record(
            ((self.now) - (__XlateTimedelta::from_parts(13, 0, 0, 0, 0, 0, 0))),
            "MESSAGE".to_string(),
        )];
        __xlate_assert_cmp(
            __XlatePyVal::Float((compute_altitude(rec, self.now))),
            __XlatePyVal::Float((1.0)),
            "less",
            self.__base.long_message,
            None,
        );
        let mut old = vec![_record(
            ((self.now) - (__XlateTimedelta::from_parts(30, 0, 0, 0, 0, 0, 0))),
            "MESSAGE".to_string(),
        )];
        __xlate_assert_eq(
            __XlatePyVal::Float((compute_altitude(old, self.now))),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_future_records_ignored(&mut self) {
        let mut rec = vec![_record(
            ((self.now) + (__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 1, 0))),
            "MESSAGE".to_string(),
        )];
        __xlate_assert_eq(
            __XlatePyVal::Float((compute_altitude(rec, self.now))),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_accumulates_multiple_events(&mut self) {
        let mut recs = vec![
            _record(self.now, "MESSAGE".to_string()),
            _record(self.now, "VOICE".to_string()),
        ];
        __xlate_assert_almost_eq(
            __XlatePyVal::Float((compute_altitude(recs, self.now))),
            __XlatePyVal::Float((210.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
    }
    pub fn test_band_labels(&mut self) {
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_27 = (altitude_band(5000.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_27.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_27.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("成層圏").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_30 = (altitude_band(1500.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_30.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_30.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("巡航高度").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_33 = (altitude_band(400.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_33.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_33.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("低空飛行").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_36 = (altitude_band(100.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_36.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_36.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("降下中").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_39 = (altitude_band(10.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_39.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_39.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("墜落寸前").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_42 = (altitude_band(0.5)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_42.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_42.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("墜落").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                {
                    let __pyt_45 = (altitude_band(0.0)).clone();
                    __XlatePyVal::Tuple(vec![
                        __XlatePyVal::Str((&__pyt_45.0).to_string()),
                        __XlatePyVal::Int((*(&__pyt_45.1)) as i128),
                    ])
                },
                __XlatePyVal::Int((0) as i128),
            ),
            __XlatePyVal::Str(("墜落").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_hours_until_crash(&mut self) {
        {
            let __v = match &(hours_until_crash(0.5)) {
                Some(__pyv_47) => __XlatePyVal::Float(*(__pyv_47)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        let mut hl = crate::core::game::seizon::cog::ALTITUDE_HALF_LIFE_HOURS;
        __xlate_assert_almost_eq(
            match &(hours_until_crash(1024.0)) {
                Some(__pyv_49) => __XlatePyVal::Float(*(__pyv_49)),
                None => __XlatePyVal::Null,
            },
            __xlate_py_binop(
                "*",
                __XlatePyVal::Float((hl)),
                __XlatePyVal::Int((10) as i128),
            ),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_almost_eq(
            match &(hours_until_crash(1.0)) {
                Some(__pyv_51) => __XlatePyVal::Float(*(__pyv_51)),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Float((0.0)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
    }
}

pub struct HindoAltitudeDisplayTests {
    pub __base: __XlateTestCase,
}
impl HindoAltitudeDisplayTests {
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
                        "_run_hindo" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self._run_hindo(todo!("UNIMPLEMENTED: cleanup method argument")))
                                    .await;
                            });
                        }),
                        "test_shows_altitude_not_counts" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_shows_altitude_not_counts()).await;
                            });
                        }),
                        "test_no_records_is_data_none" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_no_records_is_data_none()).await;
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
                        "_run_hindo" => {
                            __xlate_catch_future(async {
                                (self._run_hindo(todo!("UNIMPLEMENTED: cleanup method argument")))
                                    .await;
                            })
                            .await
                        }
                        "test_shows_altitude_not_counts" => {
                            __xlate_catch_future(async {
                                (self.test_shows_altitude_not_counts()).await;
                            })
                            .await
                        }
                        "test_no_records_is_data_none" => {
                            __xlate_catch_future(async {
                                (self.test_no_records_is_data_none()).await;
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
    pub async fn _run_hindo(&mut self, records: Vec<Value>) -> Vec<String> {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (7).to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("streak_count").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                            (
                                ("is_frozen").to_string(),
                                serde_json::to_value(&(false)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        cog._activities_since = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::List(
                (records)
                    .iter()
                    .map(|__pyv_54| __xlate_py_from_json((__pyv_54)))
                    .collect(),
            ));
            __mock
        };
        cog._latest_activity = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::Null);
            __mock
        };
        let mut replies = vec![];
        // UNIMPLEMENTED: function `fake_reply` has unannotated parameter(s): interaction, embed, ephemeral, view (tests/test_seizon.py:298:8)
        cog._reply = fake_reply;
        let mut target = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "display_name".to_string(),
                serde_json::to_value(&("誰か")).unwrap(),
            ),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
            (
                "display_avatar".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "url".to_string(),
                        serde_json::to_value(&("https://example.com/a.png")).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        let mut interaction = __XlateNamespace::new(vec![(
            "user".to_string(),
            serde_json::to_value(&(target)).unwrap(),
        )]);
        (cog.hindo(interaction, target)).await;
        replies
    }
    pub async fn test_shows_altitude_not_counts(&mut self) {
        let mut now = __XlateDatetime::now(Some(__XlateTimezone::utc()));
        let mut records = vec![
            _record(now, "VOICE".to_string()),
            _record(now, "MESSAGE".to_string()),
        ];
        let mut replies = (self._run_hindo(records)).await;
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (replies)
                        .iter()
                        .map(|__pyv_57| __XlatePyVal::Str((__pyv_57).to_string()))
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&(replies), 0 as i64);
        __xlate_assert_eq(
            __xlate_py_attr(__XlatePyVal::Str((embed).to_string()), "title"),
            __XlatePyVal::Str(("現在の高度 - 誰か").to_string()),
            self.__base.long_message,
            None,
        );
        let mut fields = embed
            .fields
            .into_iter()
            .map(|f| (f.name, f.value))
            .collect::<std::collections::HashMap<_, _>>();
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
    }
    pub async fn test_no_records_is_data_none(&mut self) {
        let mut replies = (self._run_hindo(Vec::<serde_json::Value>::new())).await;
        __xlate_assert_eq(
            __xlate_py_attr(
                __xlate_py_subscript(
                    __XlatePyVal::List(
                        (replies)
                            .iter()
                            .map(|__pyv_61| __XlatePyVal::Str((__pyv_61).to_string()))
                            .collect(),
                    ),
                    __XlatePyVal::Int((0) as i128),
                ),
                "title",
            ),
            __XlatePyVal::Str(("データなし").to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct RankingAltitudeTests {
    pub __base: __XlateTestCase,
}
impl RankingAltitudeTests {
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
                        "test_active_ranking_uses_altitude" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_active_ranking_uses_altitude()).await;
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
                        "test_active_ranking_uses_altitude" => {
                            __xlate_catch_future(async {
                                (self.test_active_ranking_uses_altitude()).await;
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
    pub async fn test_active_ranking_uses_altitude(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![
                    (
                        (7).to_string(),
                        (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                    ),
                    (
                        (8).to_string(),
                        (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        );
        let mut now = __XlateDatetime::now(Some(__XlateTimezone::utc()));
        let mut rows = vec![
            serde_json::Value::Object(
                vec![
                    (("user_id").to_string(), serde_json::to_value(&(7)).unwrap()),
                    (
                        ("detected_at").to_string(),
                        serde_json::to_value(&(now.isoformat())).unwrap(),
                    ),
                    (
                        ("signal_type").to_string(),
                        serde_json::to_value(&("VOICE")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (("user_id").to_string(), serde_json::to_value(&(8)).unwrap()),
                    (
                        ("detected_at").to_string(),
                        serde_json::to_value(&(now.isoformat())).unwrap(),
                    ),
                    (
                        ("signal_type").to_string(),
                        serde_json::to_value(&("PRESENCE")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        ];
        cog._fetch_all = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::List(
                (rows)
                    .iter()
                    .map(|__pyv_64| __xlate_py_from_json((__pyv_64)))
                    .collect(),
            ));
            __mock
        };
        let mut replies = vec![];
        // UNIMPLEMENTED: function `fake_reply` has unannotated parameter(s): interaction, embed, ephemeral, file (tests/test_seizon.py:342:8)
        cog._reply = fake_reply;
        // project import `core.game.seizon.cog` resolved via crate::
        let mut captured = serde_json::Value::Object(vec![].into_iter().collect());
        let mut real_render = seizon_cog.render_leaderboard_png;
        // UNIMPLEMENTED: return type of `spy_render` cannot be determined uniquely from its return statements (tests/test_seizon.py:351:8)
        todo!("UNIMPLEMENTED: addCleanup: addCleanup setattr on a non-mock target is unsupported");
        seizon_cog.render_leaderboard_png = spy_render;
        let mut interaction = __XlateNamespace::new(vec![
            ("guild".to_string(), serde_json::to_value(&(())).unwrap()),
            (
                "response".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "defer".to_string(),
                        serde_json::to_value(&(__XlateMock::new("AsyncMock"))).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        (cog.ranking(interaction, "active".to_string())).await;
        let (mut embed, mut file) = __xlate_index(&(replies), 0 as i64);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        let mut board_rows = (((captured)
            .get("sections")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sections")))
            .clone())
        .get((0) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone())
        .get((1) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone();
        let mut values = {
            let __v = (board_rows);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        }
        .map(|row| row.get("value").cloned().unwrap_or(serde_json::Value::Null))
        .collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::List(
                (values)
                    .iter()
                    .map(|__pyv_66| __xlate_py_from_json((__pyv_66)))
                    .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("120 m").to_string()),
                __XlatePyVal::Str(("30 m").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                ({
                    let __v = (board_rows);
                    let mut __items: Vec<Value> = Vec::new();
                    if let Some(__o) = __v.as_object() {
                        __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                    } else if let Some(__a) = __v.as_array() {
                        __items = __a.clone();
                    } else if let Some(__s) = __v.as_str() {
                        __items = __s
                            .chars()
                            .map(|__c| Value::String(__c.to_string()))
                            .collect();
                    }
                    __items.into_iter()
                }
                .map(|row| {
                    row.get("user_id")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null)
                })
                .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_68| __xlate_py_from_json((__pyv_68)))
                .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Int((7) as i128),
                __XlatePyVal::Int((8) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("回").to_string()),
            __xlate_py_method(
                __XlatePyVal::Str((" ").to_string()),
                "join",
                vec![__XlatePyVal::List(
                    (values)
                        .iter()
                        .map(|__pyv_71| __xlate_py_from_json((__pyv_71)))
                        .collect(),
                )],
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub struct HourlyProfileTests {
    pub __base: __XlateTestCase,
    pub analysis: Option<Value>,
    pub now: __XlateDatetime,
}
impl HourlyProfileTests {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            analysis: None,
            now: __XlateDatetime::from_timestamp(0.0, None),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            analysis: None,
            now: __XlateDatetime::from_timestamp(0.0, None),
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
                        "_rec" => __xlate_catch(|| {
                            self._rec(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_averages_from_daily_counts" => __xlate_catch(|| {
                            self.test_averages_from_daily_counts();
                        }),
                        "test_today_is_excluded_as_partial_day" => __xlate_catch(|| {
                            self.test_today_is_excluded_as_partial_day();
                        }),
                        "test_utc_records_convert_to_jst_hours" => __xlate_catch(|| {
                            self.test_utc_records_convert_to_jst_hours();
                        }),
                        "test_old_and_future_records_ignored" => __xlate_catch(|| {
                            self.test_old_and_future_records_ignored();
                        }),
                        "test_insufficient_days_returns_none" => __xlate_catch(|| {
                            self.test_insufficient_days_returns_none();
                        }),
                        "test_chart_renders_png" => __xlate_catch(|| {
                            self.test_chart_renders_png();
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
        // project import `core.game.seizon` resolved via crate::
        self.analysis = Some(serde_json::to_value(&(analysis)).unwrap());
        self.now = __XlateDatetime::new(2026, 11, 7, 12, 0, 0, 0, Some(__data_JST()))
            .astimezone(__XlateTimezone::utc());
    }
    pub fn _rec(&mut self, jst_dt: __XlateDatetime) -> Value {
        serde_json::Value::Object(
            vec![(
                ("detected_at").to_string(),
                serde_json::to_value(&(jst_dt.astimezone(__XlateTimezone::utc()).isoformat()))
                    .unwrap(),
            )]
            .into_iter()
            .collect(),
        )
    }
    pub fn test_averages_from_daily_counts(&mut self) {
        let mut a = self.analysis;
        let mut records: Vec<Value> = Vec::new();
        for _ in 0..3 {
            records.push(self._rec(__XlateDatetime::new(
                2026,
                11,
                6,
                21,
                30,
                0,
                0,
                Some(__data_JST()),
            )));
        }
        records.push(self._rec(__XlateDatetime::new(
            2026,
            11,
            5,
            21,
            5,
            0,
            0,
            Some(__data_JST()),
        )));
        for _ in 0..2 {
            records.push(self._rec(__XlateDatetime::new(
                2026,
                11,
                4,
                9,
                15,
                0,
                0,
                Some(__data_JST()),
            )));
        }
        let mut profile = a.average_hourly_profile(records, self.now);
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((profile.averages).len() as i64) as i128),
            __XlatePyVal::Int((24) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_today_is_excluded_as_partial_day(&mut self) {
        let mut a = self.analysis;
        let mut records = (0..5)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| {
                self._rec(__XlateDatetime::new(
                    2026,
                    11,
                    7,
                    10,
                    0,
                    0,
                    0,
                    Some(__data_JST()),
                ))
            })
            .collect::<Vec<_>>();
        records.extend(
            (0..2)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| {
                    self._rec(__XlateDatetime::new(
                        2026,
                        11,
                        6,
                        10,
                        0,
                        0,
                        0,
                        Some(__data_JST()),
                    ))
                })
                .collect::<Vec<_>>(),
        );
        records.extend(vec![self._rec(__XlateDatetime::new(
            2026,
            11,
            5,
            10,
            0,
            0,
            0,
            Some(__data_JST()),
        ))]);
        records.extend(vec![self._rec(__XlateDatetime::new(
            2026,
            11,
            4,
            10,
            0,
            0,
            0,
            Some(__data_JST()),
        ))]);
        let mut profile = a.average_hourly_profile(records, self.now);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_utc_records_convert_to_jst_hours(&mut self) {
        let mut a = self.analysis;
        let mut records: Vec<Value> = Vec::new();
        for day in {
            let __t = ((3, 4, 5));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            records.push(serde_json::Value::Object(
                vec![(
                    ("detected_at").to_string(),
                    serde_json::to_value(
                        &(__XlateDatetime::new(
                            2026,
                            11,
                            day,
                            16,
                            0,
                            0,
                            0,
                            Some(__XlateTimezone::utc()),
                        )
                        .isoformat()),
                    )
                    .unwrap(),
                )]
                .into_iter()
                .collect(),
            ));
        }
        let mut profile = a.average_hourly_profile(records, self.now);
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_old_and_future_records_ignored(&mut self) {
        let mut a = self.analysis;
        let mut records = (0..3)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| {
                self._rec(__XlateDatetime::new(
                    2026,
                    9,
                    1,
                    12,
                    0,
                    0,
                    0,
                    Some(__data_JST()),
                ))
            })
            .collect::<Vec<_>>();
        records.extend(
            (0..3)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| {
                    self._rec(__XlateDatetime::new(
                        2026,
                        12,
                        1,
                        12,
                        0,
                        0,
                        0,
                        Some(__data_JST()),
                    ))
                })
                .collect::<Vec<_>>(),
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_insufficient_days_returns_none(&mut self) {
        let mut a = self.analysis;
        let mut records = (0..10)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| {
                self._rec(__XlateDatetime::new(
                    2026,
                    11,
                    6,
                    12,
                    0,
                    0,
                    0,
                    Some(__data_JST()),
                ))
            })
            .collect::<Vec<_>>();
        records.extend(
            (0..10)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| {
                    self._rec(__XlateDatetime::new(
                        2026,
                        11,
                        5,
                        12,
                        0,
                        0,
                        0,
                        Some(__data_JST()),
                    ))
                })
                .collect::<Vec<_>>(),
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chart_renders_png(&mut self) {
        let mut a = self.analysis;
        let mut records: Vec<Value> = Vec::new();
        for day in {
            let __t = ((4, 5, 6));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            for _ in 0..2 {
                records.push(self._rec(__XlateDatetime::new(
                    2026,
                    11,
                    day,
                    22,
                    45,
                    0,
                    0,
                    Some(__data_JST()),
                )));
            }
        }
        let mut profile = a.average_hourly_profile(records, self.now);
        let mut png = a.render_hourly_chart(profile);
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        __xlate_assert_cmp(
            __XlatePyVal::Int(((png).len() as i64) as i128),
            __XlatePyVal::Int((1000) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
    }
}

pub struct AnalysisActionTests {
    pub __base: __XlateTestCase,
}
impl AnalysisActionTests {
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
                        "test_insufficient_data_branch" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_insufficient_data_branch()).await;
                            });
                        }),
                        "test_chart_branch_sends_view_and_file" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_chart_branch_sends_view_and_file()).await;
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
                        "test_insufficient_data_branch" => {
                            __xlate_catch_future(async {
                                (self.test_insufficient_data_branch()).await;
                            })
                            .await
                        }
                        "test_chart_branch_sends_view_and_file" => {
                            __xlate_catch_future(async {
                                (self.test_chart_branch_sends_view_and_file()).await;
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
    pub async fn test_insufficient_data_branch(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (7).to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("streak_count").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                            (
                                ("is_frozen").to_string(),
                                serde_json::to_value(&(false)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        cog._activities_since = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::List(vec![]));
            __mock
        };
        let mut replies = vec![];
        // UNIMPLEMENTED: function `fake_reply` has unannotated parameter(s): interaction, embed, ephemeral, view (tests/test_seizon.py:463:8)
        cog._reply = fake_reply;
        let mut user = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "display_name".to_string(),
                serde_json::to_value(&("誰か")).unwrap(),
            ),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
        ]);
        let mut interaction = __XlateNamespace::new(vec![
            ("user".to_string(), serde_json::to_value(&(user)).unwrap()),
            (
                "response".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "is_done".to_string(),
                        serde_json::Value::Null,
                    )])),
                )
                .unwrap(),
            ),
        ]);
        (cog.analysis(interaction)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(((replies).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let (mut embed, mut ephemeral) = __xlate_index(&(replies), 0 as i64);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub async fn test_chart_branch_sends_view_and_file(&mut self) {
        let mut cog = _cog(
            &(serde_json::Value::Object(
                vec![(
                    (7).to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("streak_count").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                            (
                                ("is_frozen").to_string(),
                                serde_json::to_value(&(false)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        let mut now = __XlateDatetime::now(Some(__XlateTimezone::utc()));
        let mut records: Vec<Value> = Vec::new();
        for days_ago in {
            let __t = ((1, 2, 3));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let mut ts = ((now) - (__XlateTimedelta::from_parts(days_ago, 0, 0, 0, 0, 0, 0)));
            records.push(serde_json::Value::Object(
                vec![
                    (
                        ("detected_at").to_string(),
                        serde_json::to_value(&(ts.isoformat())).unwrap(),
                    ),
                    (
                        ("signal_type").to_string(),
                        serde_json::to_value(&("MESSAGE")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        cog._activities_since = {
            let __mock = __XlateMock::new("AsyncMock");
            __mock.set_return_py(__XlatePyVal::List(
                (records)
                    .iter()
                    .map(|__pyv_74| __xlate_py_from_json((__pyv_74)))
                    .collect(),
            ));
            __mock
        };
        let mut sent = serde_json::Value::Object(vec![].into_iter().collect());
        // UNIMPLEMENTED: function `fake_reply_view` has unannotated parameter(s): interaction, view, file (tests/test_seizon.py:489:8)
        cog._reply_view = fake_reply_view;
        let mut user = __XlateNamespace::new(vec![
            ("id".to_string(), serde_json::to_value(&(7)).unwrap()),
            (
                "display_name".to_string(),
                serde_json::to_value(&("誰か")).unwrap(),
            ),
            (
                "mention".to_string(),
                serde_json::to_value(&("<@7>")).unwrap(),
            ),
        ]);
        let mut interaction = __XlateNamespace::new(vec![
            ("user".to_string(), serde_json::to_value(&(user)).unwrap()),
            (
                "response".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "is_done".to_string(),
                        serde_json::Value::Null,
                    )])),
                )
                .unwrap(),
            ),
        ]);
        (cog.analysis(interaction)).await;
        __xlate_assert_in(
            __XlatePyVal::Str(("view").to_string()),
            __xlate_py_from_json(&(sent)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((sent)
                    .get("file")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "file")))
                    .clone()
                    .get("filename")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null)),
            ),
            __XlatePyVal::Str(("fujo_analysis.png").to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct SimpleEmbedTests {
    pub __base: __XlateTestCase,
}
impl SimpleEmbedTests {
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
                        "test_footer_and_color" => __xlate_catch(|| {
                            self.test_footer_and_color();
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
    pub fn test_footer_and_color(&mut self) {
        let mut embed = crate::core::game::seizon::cog::FujoSurvival::create_simple_embed(
            "題".to_string(),
            "文".to_string(),
            1193046,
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
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_seizon",
                    &[
                        (
                            "TransientErrorTests",
                            &[
                                "test_api_unavailable_code_is_transient",
                                "test_gateway_html_error",
                                "test_gateway_html_in_details",
                                "test_permanent_error_is_not_transient",
                                "test_plain_error_is_not_gateway_html",
                                "test_transient_by_class_name",
                                "test_transient_by_message_fallback",
                            ],
                        ),
                        ("ParseTsTests", &["test_z_suffix_and_naive"]),
                        (
                            "CalculateTitleTests",
                            &[
                                "test_few_records_is_general_survivor",
                                "test_message_heavy",
                                "test_night_owl",
                                "test_presence_only_is_rom",
                                "test_voice_heavy",
                            ],
                        ),
                        (
                            "StreakUpdateTests",
                            &[
                                "test_first_activity_starts_streak",
                                "test_freeze_covers_one_day_gap_and_is_consumed",
                                "test_gap_resets_streak",
                                "test_same_day_keeps_streak_and_clears_pester",
                                "test_yesterday_continues_streak",
                            ],
                        ),
                        (
                            "RecordActivityGateTests",
                            &[
                                "test_registered_user_is_spawned",
                                "test_throttled_within_interval",
                                "test_unregistered_user_is_ignored",
                            ],
                        ),
                        (
                            "StatusEmbedTests",
                            &[
                                "test_no_activity_yet",
                                "test_status_thresholds",
                                "test_unregistered_returns_none",
                            ],
                        ),
                        (
                            "AltitudeModelTests",
                            &[
                                "test_accumulates_multiple_events",
                                "test_band_labels",
                                "test_decays_with_half_life",
                                "test_future_records_ignored",
                                "test_hours_until_crash",
                                "test_long_inactivity_approaches_zero",
                                "test_signal_weights_order",
                                "test_single_detection_gives_full_boost",
                            ],
                        ),
                        (
                            "HindoAltitudeDisplayTests",
                            &[
                                "test_no_records_is_data_none",
                                "test_shows_altitude_not_counts",
                            ],
                        ),
                        (
                            "RankingAltitudeTests",
                            &["test_active_ranking_uses_altitude"],
                        ),
                        (
                            "HourlyProfileTests",
                            &[
                                "test_averages_from_daily_counts",
                                "test_chart_renders_png",
                                "test_insufficient_days_returns_none",
                                "test_old_and_future_records_ignored",
                                "test_today_is_excluded_as_partial_day",
                                "test_utc_records_convert_to_jst_hours",
                            ],
                        ),
                        (
                            "AnalysisActionTests",
                            &[
                                "test_chart_branch_sends_view_and_file",
                                "test_insufficient_data_branch",
                            ],
                        ),
                        ("SimpleEmbedTests", &["test_footer_and_color"]),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_seizon");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_accumulates_multiple_events",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_band_labels",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_decays_with_half_life",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_future_records_ignored",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_hours_until_crash",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_long_inactivity_approaches_zero",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_signal_weights_order",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AltitudeModelTests",
                "test_single_detection_gives_full_boost",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_accumulates_multiple_events",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_accumulates_multiple_events (tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_accumulates_multiple_events (tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events)", "tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events"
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
                                __ut_case.test_accumulates_multiple_events();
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
                        __ut_result.finish_test("test_accumulates_multiple_events (tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events)", "tests.test_seizon.AltitudeModelTests.test_accumulates_multiple_events", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_band_labels",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_band_labels (tests.test_seizon.AltitudeModelTests.test_band_labels)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_band_labels (tests.test_seizon.AltitudeModelTests.test_band_labels)", "tests.test_seizon.AltitudeModelTests.test_band_labels", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_band_labels".to_string();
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
                                __ut_case.test_band_labels();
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
                        __ut_result.finish_test("test_band_labels (tests.test_seizon.AltitudeModelTests.test_band_labels)", "tests.test_seizon.AltitudeModelTests.test_band_labels", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_decays_with_half_life",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_decays_with_half_life (tests.test_seizon.AltitudeModelTests.test_decays_with_half_life)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_decays_with_half_life (tests.test_seizon.AltitudeModelTests.test_decays_with_half_life)", "tests.test_seizon.AltitudeModelTests.test_decays_with_half_life", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_decays_with_half_life"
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
                                __ut_case.test_decays_with_half_life();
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
                        __ut_result.finish_test("test_decays_with_half_life (tests.test_seizon.AltitudeModelTests.test_decays_with_half_life)", "tests.test_seizon.AltitudeModelTests.test_decays_with_half_life", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_future_records_ignored",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_future_records_ignored (tests.test_seizon.AltitudeModelTests.test_future_records_ignored)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_future_records_ignored (tests.test_seizon.AltitudeModelTests.test_future_records_ignored)", "tests.test_seizon.AltitudeModelTests.test_future_records_ignored", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_future_records_ignored"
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
                                __ut_case.test_future_records_ignored();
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
                        __ut_result.finish_test("test_future_records_ignored (tests.test_seizon.AltitudeModelTests.test_future_records_ignored)", "tests.test_seizon.AltitudeModelTests.test_future_records_ignored", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_hours_until_crash",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_hours_until_crash (tests.test_seizon.AltitudeModelTests.test_hours_until_crash)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_hours_until_crash (tests.test_seizon.AltitudeModelTests.test_hours_until_crash)", "tests.test_seizon.AltitudeModelTests.test_hours_until_crash", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_hours_until_crash"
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
                                __ut_case.test_hours_until_crash();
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
                        __ut_result.finish_test("test_hours_until_crash (tests.test_seizon.AltitudeModelTests.test_hours_until_crash)", "tests.test_seizon.AltitudeModelTests.test_hours_until_crash", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_long_inactivity_approaches_zero",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_long_inactivity_approaches_zero (tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_long_inactivity_approaches_zero (tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero)", "tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero".to_string();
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
                                __ut_case.test_long_inactivity_approaches_zero();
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
                        __ut_result.finish_test("test_long_inactivity_approaches_zero (tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero)", "tests.test_seizon.AltitudeModelTests.test_long_inactivity_approaches_zero", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_signal_weights_order",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_signal_weights_order (tests.test_seizon.AltitudeModelTests.test_signal_weights_order)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_signal_weights_order (tests.test_seizon.AltitudeModelTests.test_signal_weights_order)", "tests.test_seizon.AltitudeModelTests.test_signal_weights_order", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AltitudeModelTests.test_signal_weights_order"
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
                                __ut_case.test_signal_weights_order();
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
                        __ut_result.finish_test("test_signal_weights_order (tests.test_seizon.AltitudeModelTests.test_signal_weights_order)", "tests.test_seizon.AltitudeModelTests.test_signal_weights_order", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AltitudeModelTests",
                        "test_single_detection_gives_full_boost",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_single_detection_gives_full_boost (tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_single_detection_gives_full_boost (tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost)", "tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AltitudeModelTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost".to_string();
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
                                __ut_case.test_single_detection_gives_full_boost();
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
                        __ut_result.finish_test("test_single_detection_gives_full_boost (tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost)", "tests.test_seizon.AltitudeModelTests.test_single_detection_gives_full_boost", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AnalysisActionTests",
                "test_chart_branch_sends_view_and_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "AnalysisActionTests",
                "test_insufficient_data_branch",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AnalysisActionTests",
                        "test_chart_branch_sends_view_and_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chart_branch_sends_view_and_file (tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chart_branch_sends_view_and_file (tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file)", "tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AnalysisActionTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file".to_string();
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
                                __ut_case.test_chart_branch_sends_view_and_file(),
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
                        __ut_result.finish_test("test_chart_branch_sends_view_and_file (tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file)", "tests.test_seizon.AnalysisActionTests.test_chart_branch_sends_view_and_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "AnalysisActionTests",
                        "test_insufficient_data_branch",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_insufficient_data_branch (tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_insufficient_data_branch (tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch)", "tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = AnalysisActionTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch"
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
                                __ut_case.test_insufficient_data_branch(),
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
                        __ut_result.finish_test("test_insufficient_data_branch (tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch)", "tests.test_seizon.AnalysisActionTests.test_insufficient_data_branch", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "CalculateTitleTests",
                "test_few_records_is_general_survivor",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "CalculateTitleTests",
                "test_message_heavy",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "CalculateTitleTests",
                "test_night_owl",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "CalculateTitleTests",
                "test_presence_only_is_rom",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "CalculateTitleTests",
                "test_voice_heavy",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "CalculateTitleTests",
                        "test_few_records_is_general_survivor",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_few_records_is_general_survivor (tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_few_records_is_general_survivor (tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor)", "tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = CalculateTitleTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor".to_string();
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
                                __ut_case.test_few_records_is_general_survivor();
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
                        __ut_result.finish_test("test_few_records_is_general_survivor (tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor)", "tests.test_seizon.CalculateTitleTests.test_few_records_is_general_survivor", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "CalculateTitleTests",
                        "test_message_heavy",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_message_heavy (tests.test_seizon.CalculateTitleTests.test_message_heavy)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_message_heavy (tests.test_seizon.CalculateTitleTests.test_message_heavy)", "tests.test_seizon.CalculateTitleTests.test_message_heavy", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = CalculateTitleTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.CalculateTitleTests.test_message_heavy".to_string();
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
                                __ut_case.test_message_heavy();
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
                        __ut_result.finish_test("test_message_heavy (tests.test_seizon.CalculateTitleTests.test_message_heavy)", "tests.test_seizon.CalculateTitleTests.test_message_heavy", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "CalculateTitleTests",
                        "test_night_owl",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_night_owl (tests.test_seizon.CalculateTitleTests.test_night_owl)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test(
                            "test_night_owl (tests.test_seizon.CalculateTitleTests.test_night_owl)",
                            "tests.test_seizon.CalculateTitleTests.test_night_owl",
                            "skip",
                            "",
                            &__ut_reason,
                            &[],
                            &[],
                        );
                    } else {
                        let mut __ut_case = CalculateTitleTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.CalculateTitleTests.test_night_owl".to_string();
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
                                __ut_case.test_night_owl();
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
                            "test_night_owl (tests.test_seizon.CalculateTitleTests.test_night_owl)",
                            "tests.test_seizon.CalculateTitleTests.test_night_owl",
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
                        "tests.test_seizon",
                        "CalculateTitleTests",
                        "test_presence_only_is_rom",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_presence_only_is_rom (tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_presence_only_is_rom (tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom)", "tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = CalculateTitleTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom"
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
                                __ut_case.test_presence_only_is_rom();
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
                        __ut_result.finish_test("test_presence_only_is_rom (tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom)", "tests.test_seizon.CalculateTitleTests.test_presence_only_is_rom", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "CalculateTitleTests",
                        "test_voice_heavy",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test(
                        "test_voice_heavy (tests.test_seizon.CalculateTitleTests.test_voice_heavy)",
                    );
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_voice_heavy (tests.test_seizon.CalculateTitleTests.test_voice_heavy)", "tests.test_seizon.CalculateTitleTests.test_voice_heavy", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = CalculateTitleTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.CalculateTitleTests.test_voice_heavy".to_string();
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
                                __ut_case.test_voice_heavy();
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
                        __ut_result.finish_test("test_voice_heavy (tests.test_seizon.CalculateTitleTests.test_voice_heavy)", "tests.test_seizon.CalculateTitleTests.test_voice_heavy", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HindoAltitudeDisplayTests",
                "test_no_records_is_data_none",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HindoAltitudeDisplayTests",
                "test_shows_altitude_not_counts",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HindoAltitudeDisplayTests",
                        "test_no_records_is_data_none",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_records_is_data_none (tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_records_is_data_none (tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none)", "tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HindoAltitudeDisplayTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none".to_string();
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
                                __ut_case.test_no_records_is_data_none(),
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
                        __ut_result.finish_test("test_no_records_is_data_none (tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none)", "tests.test_seizon.HindoAltitudeDisplayTests.test_no_records_is_data_none", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HindoAltitudeDisplayTests",
                        "test_shows_altitude_not_counts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_shows_altitude_not_counts (tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_shows_altitude_not_counts (tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts)", "tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HindoAltitudeDisplayTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts".to_string();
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
                                __ut_case.test_shows_altitude_not_counts(),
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
                        __ut_result.finish_test("test_shows_altitude_not_counts (tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts)", "tests.test_seizon.HindoAltitudeDisplayTests.test_shows_altitude_not_counts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_averages_from_daily_counts",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_chart_renders_png",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_insufficient_days_returns_none",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_old_and_future_records_ignored",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_today_is_excluded_as_partial_day",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "HourlyProfileTests",
                "test_utc_records_convert_to_jst_hours",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_averages_from_daily_counts",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_averages_from_daily_counts (tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_averages_from_daily_counts (tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts)", "tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts"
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
                                __ut_case.test_averages_from_daily_counts();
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
                        __ut_result.finish_test("test_averages_from_daily_counts (tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts)", "tests.test_seizon.HourlyProfileTests.test_averages_from_daily_counts", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_chart_renders_png",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chart_renders_png (tests.test_seizon.HourlyProfileTests.test_chart_renders_png)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chart_renders_png (tests.test_seizon.HourlyProfileTests.test_chart_renders_png)", "tests.test_seizon.HourlyProfileTests.test_chart_renders_png", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.HourlyProfileTests.test_chart_renders_png"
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
                                __ut_case.test_chart_renders_png();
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
                        __ut_result.finish_test("test_chart_renders_png (tests.test_seizon.HourlyProfileTests.test_chart_renders_png)", "tests.test_seizon.HourlyProfileTests.test_chart_renders_png", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_insufficient_days_returns_none",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_insufficient_days_returns_none (tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_insufficient_days_returns_none (tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none)", "tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none".to_string();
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
                                __ut_case.test_insufficient_days_returns_none();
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
                        __ut_result.finish_test("test_insufficient_days_returns_none (tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none)", "tests.test_seizon.HourlyProfileTests.test_insufficient_days_returns_none", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_old_and_future_records_ignored",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_old_and_future_records_ignored (tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_old_and_future_records_ignored (tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored)", "tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored".to_string();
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
                                __ut_case.test_old_and_future_records_ignored();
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
                        __ut_result.finish_test("test_old_and_future_records_ignored (tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored)", "tests.test_seizon.HourlyProfileTests.test_old_and_future_records_ignored", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_today_is_excluded_as_partial_day",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_today_is_excluded_as_partial_day (tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_today_is_excluded_as_partial_day (tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day)", "tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day".to_string();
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
                                __ut_case.test_today_is_excluded_as_partial_day();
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
                        __ut_result.finish_test("test_today_is_excluded_as_partial_day (tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day)", "tests.test_seizon.HourlyProfileTests.test_today_is_excluded_as_partial_day", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "HourlyProfileTests",
                        "test_utc_records_convert_to_jst_hours",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_utc_records_convert_to_jst_hours (tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_utc_records_convert_to_jst_hours (tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours)", "tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = HourlyProfileTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours".to_string();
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
                                __ut_case.test_utc_records_convert_to_jst_hours();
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
                        __ut_result.finish_test("test_utc_records_convert_to_jst_hours (tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours)", "tests.test_seizon.HourlyProfileTests.test_utc_records_convert_to_jst_hours", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "ParseTsTests",
                "test_z_suffix_and_naive",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "ParseTsTests",
                        "test_z_suffix_and_naive",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_z_suffix_and_naive (tests.test_seizon.ParseTsTests.test_z_suffix_and_naive)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_z_suffix_and_naive (tests.test_seizon.ParseTsTests.test_z_suffix_and_naive)", "tests.test_seizon.ParseTsTests.test_z_suffix_and_naive", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = ParseTsTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.ParseTsTests.test_z_suffix_and_naive".to_string();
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
                                __ut_case.test_z_suffix_and_naive();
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
                        __ut_result.finish_test("test_z_suffix_and_naive (tests.test_seizon.ParseTsTests.test_z_suffix_and_naive)", "tests.test_seizon.ParseTsTests.test_z_suffix_and_naive", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "RankingAltitudeTests",
                "test_active_ranking_uses_altitude",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "RankingAltitudeTests",
                        "test_active_ranking_uses_altitude",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_active_ranking_uses_altitude (tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_active_ranking_uses_altitude (tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude)", "tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RankingAltitudeTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude".to_string();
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
                                __ut_case.test_active_ranking_uses_altitude(),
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
                        __ut_result.finish_test("test_active_ranking_uses_altitude (tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude)", "tests.test_seizon.RankingAltitudeTests.test_active_ranking_uses_altitude", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "RecordActivityGateTests",
                "test_registered_user_is_spawned",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "RecordActivityGateTests",
                "test_throttled_within_interval",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "RecordActivityGateTests",
                "test_unregistered_user_is_ignored",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "RecordActivityGateTests",
                        "test_registered_user_is_spawned",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_registered_user_is_spawned (tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_registered_user_is_spawned (tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned)", "tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RecordActivityGateTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned".to_string();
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
                                __ut_case.test_registered_user_is_spawned(),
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
                        __ut_result.finish_test("test_registered_user_is_spawned (tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned)", "tests.test_seizon.RecordActivityGateTests.test_registered_user_is_spawned", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "RecordActivityGateTests",
                        "test_throttled_within_interval",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_throttled_within_interval (tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_throttled_within_interval (tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval)", "tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RecordActivityGateTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval".to_string();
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
                                __ut_case.test_throttled_within_interval(),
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
                        __ut_result.finish_test("test_throttled_within_interval (tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval)", "tests.test_seizon.RecordActivityGateTests.test_throttled_within_interval", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "RecordActivityGateTests",
                        "test_unregistered_user_is_ignored",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unregistered_user_is_ignored (tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unregistered_user_is_ignored (tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored)", "tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = RecordActivityGateTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored".to_string();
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
                                __ut_case.test_unregistered_user_is_ignored(),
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
                        __ut_result.finish_test("test_unregistered_user_is_ignored (tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored)", "tests.test_seizon.RecordActivityGateTests.test_unregistered_user_is_ignored", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "SimpleEmbedTests",
                "test_footer_and_color",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "SimpleEmbedTests",
                        "test_footer_and_color",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_footer_and_color (tests.test_seizon.SimpleEmbedTests.test_footer_and_color)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_footer_and_color (tests.test_seizon.SimpleEmbedTests.test_footer_and_color)", "tests.test_seizon.SimpleEmbedTests.test_footer_and_color", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SimpleEmbedTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.SimpleEmbedTests.test_footer_and_color".to_string();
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
                                __ut_case.test_footer_and_color();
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
                        __ut_result.finish_test("test_footer_and_color (tests.test_seizon.SimpleEmbedTests.test_footer_and_color)", "tests.test_seizon.SimpleEmbedTests.test_footer_and_color", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StatusEmbedTests",
                "test_no_activity_yet",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StatusEmbedTests",
                "test_status_thresholds",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StatusEmbedTests",
                "test_unregistered_returns_none",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StatusEmbedTests",
                        "test_no_activity_yet",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_activity_yet (tests.test_seizon.StatusEmbedTests.test_no_activity_yet)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_activity_yet (tests.test_seizon.StatusEmbedTests.test_no_activity_yet)", "tests.test_seizon.StatusEmbedTests.test_no_activity_yet", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StatusEmbedTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StatusEmbedTests.test_no_activity_yet".to_string();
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
                                __ut_case.test_no_activity_yet(),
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
                        __ut_result.finish_test("test_no_activity_yet (tests.test_seizon.StatusEmbedTests.test_no_activity_yet)", "tests.test_seizon.StatusEmbedTests.test_no_activity_yet", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StatusEmbedTests",
                        "test_status_thresholds",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_status_thresholds (tests.test_seizon.StatusEmbedTests.test_status_thresholds)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_status_thresholds (tests.test_seizon.StatusEmbedTests.test_status_thresholds)", "tests.test_seizon.StatusEmbedTests.test_status_thresholds", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StatusEmbedTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StatusEmbedTests.test_status_thresholds".to_string();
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
                                __ut_case.test_status_thresholds(),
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
                        __ut_result.finish_test("test_status_thresholds (tests.test_seizon.StatusEmbedTests.test_status_thresholds)", "tests.test_seizon.StatusEmbedTests.test_status_thresholds", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StatusEmbedTests",
                        "test_unregistered_returns_none",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unregistered_returns_none (tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unregistered_returns_none (tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none)", "tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StatusEmbedTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none"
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
                                __ut_case.test_unregistered_returns_none(),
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
                        __ut_result.finish_test("test_unregistered_returns_none (tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none)", "tests.test_seizon.StatusEmbedTests.test_unregistered_returns_none", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StreakUpdateTests",
                "test_first_activity_starts_streak",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StreakUpdateTests",
                "test_freeze_covers_one_day_gap_and_is_consumed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StreakUpdateTests",
                "test_gap_resets_streak",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StreakUpdateTests",
                "test_same_day_keeps_streak_and_clears_pester",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "StreakUpdateTests",
                "test_yesterday_continues_streak",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StreakUpdateTests",
                        "test_first_activity_starts_streak",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_first_activity_starts_streak (tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_first_activity_starts_streak (tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak)", "tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StreakUpdateTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak"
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
                                __ut_case.test_first_activity_starts_streak(),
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
                        __ut_result.finish_test("test_first_activity_starts_streak (tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak)", "tests.test_seizon.StreakUpdateTests.test_first_activity_starts_streak", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StreakUpdateTests",
                        "test_freeze_covers_one_day_gap_and_is_consumed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_freeze_covers_one_day_gap_and_is_consumed (tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_freeze_covers_one_day_gap_and_is_consumed (tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed)", "tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StreakUpdateTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed".to_string();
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
                                __ut_case.test_freeze_covers_one_day_gap_and_is_consumed(),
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
                        __ut_result.finish_test("test_freeze_covers_one_day_gap_and_is_consumed (tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed)", "tests.test_seizon.StreakUpdateTests.test_freeze_covers_one_day_gap_and_is_consumed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StreakUpdateTests",
                        "test_gap_resets_streak",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gap_resets_streak (tests.test_seizon.StreakUpdateTests.test_gap_resets_streak)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gap_resets_streak (tests.test_seizon.StreakUpdateTests.test_gap_resets_streak)", "tests.test_seizon.StreakUpdateTests.test_gap_resets_streak", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StreakUpdateTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StreakUpdateTests.test_gap_resets_streak"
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
                                __ut_case.test_gap_resets_streak(),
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
                        __ut_result.finish_test("test_gap_resets_streak (tests.test_seizon.StreakUpdateTests.test_gap_resets_streak)", "tests.test_seizon.StreakUpdateTests.test_gap_resets_streak", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StreakUpdateTests",
                        "test_same_day_keeps_streak_and_clears_pester",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_same_day_keeps_streak_and_clears_pester (tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_same_day_keeps_streak_and_clears_pester (tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester)", "tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StreakUpdateTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester".to_string();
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
                                __ut_case.test_same_day_keeps_streak_and_clears_pester(),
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
                        __ut_result.finish_test("test_same_day_keeps_streak_and_clears_pester (tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester)", "tests.test_seizon.StreakUpdateTests.test_same_day_keeps_streak_and_clears_pester", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "StreakUpdateTests",
                        "test_yesterday_continues_streak",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_yesterday_continues_streak (tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_yesterday_continues_streak (tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak)", "tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StreakUpdateTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak"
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
                                __ut_case.test_yesterday_continues_streak(),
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
                        __ut_result.finish_test("test_yesterday_continues_streak (tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak)", "tests.test_seizon.StreakUpdateTests.test_yesterday_continues_streak", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_api_unavailable_code_is_transient",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_gateway_html_error",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_gateway_html_in_details",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_permanent_error_is_not_transient",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_plain_error_is_not_gateway_html",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_transient_by_class_name",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_seizon",
                "TransientErrorTests",
                "test_transient_by_message_fallback",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_api_unavailable_code_is_transient",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_api_unavailable_code_is_transient (tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_api_unavailable_code_is_transient (tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient)", "tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient".to_string();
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
                                __ut_case.test_api_unavailable_code_is_transient();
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
                        __ut_result.finish_test("test_api_unavailable_code_is_transient (tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient)", "tests.test_seizon.TransientErrorTests.test_api_unavailable_code_is_transient", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_gateway_html_error",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gateway_html_error (tests.test_seizon.TransientErrorTests.test_gateway_html_error)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gateway_html_error (tests.test_seizon.TransientErrorTests.test_gateway_html_error)", "tests.test_seizon.TransientErrorTests.test_gateway_html_error", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.TransientErrorTests.test_gateway_html_error"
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
                                __ut_case.test_gateway_html_error();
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
                        __ut_result.finish_test("test_gateway_html_error (tests.test_seizon.TransientErrorTests.test_gateway_html_error)", "tests.test_seizon.TransientErrorTests.test_gateway_html_error", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_gateway_html_in_details",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gateway_html_in_details (tests.test_seizon.TransientErrorTests.test_gateway_html_in_details)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gateway_html_in_details (tests.test_seizon.TransientErrorTests.test_gateway_html_in_details)", "tests.test_seizon.TransientErrorTests.test_gateway_html_in_details", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.TransientErrorTests.test_gateway_html_in_details"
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
                                __ut_case.test_gateway_html_in_details();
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
                        __ut_result.finish_test("test_gateway_html_in_details (tests.test_seizon.TransientErrorTests.test_gateway_html_in_details)", "tests.test_seizon.TransientErrorTests.test_gateway_html_in_details", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_permanent_error_is_not_transient",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_permanent_error_is_not_transient (tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_permanent_error_is_not_transient (tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient)", "tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient".to_string();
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
                                __ut_case.test_permanent_error_is_not_transient();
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
                        __ut_result.finish_test("test_permanent_error_is_not_transient (tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient)", "tests.test_seizon.TransientErrorTests.test_permanent_error_is_not_transient", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_plain_error_is_not_gateway_html",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_plain_error_is_not_gateway_html (tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_plain_error_is_not_gateway_html (tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html)", "tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html".to_string();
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
                                __ut_case.test_plain_error_is_not_gateway_html();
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
                        __ut_result.finish_test("test_plain_error_is_not_gateway_html (tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html)", "tests.test_seizon.TransientErrorTests.test_plain_error_is_not_gateway_html", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_transient_by_class_name",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transient_by_class_name (tests.test_seizon.TransientErrorTests.test_transient_by_class_name)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transient_by_class_name (tests.test_seizon.TransientErrorTests.test_transient_by_class_name)", "tests.test_seizon.TransientErrorTests.test_transient_by_class_name", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id =
                            "tests.test_seizon.TransientErrorTests.test_transient_by_class_name"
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
                                __ut_case.test_transient_by_class_name();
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
                        __ut_result.finish_test("test_transient_by_class_name (tests.test_seizon.TransientErrorTests.test_transient_by_class_name)", "tests.test_seizon.TransientErrorTests.test_transient_by_class_name", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_seizon",
                        "TransientErrorTests",
                        "test_transient_by_message_fallback",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transient_by_message_fallback (tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transient_by_message_fallback (tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback)", "tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TransientErrorTests::new();
                        __ut_case.__base.test_id = "tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback".to_string();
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
                                __ut_case.test_transient_by_message_fallback();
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
                        __ut_result.finish_test("test_transient_by_message_fallback (tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback)", "tests.test_seizon.TransientErrorTests.test_transient_by_message_fallback", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
