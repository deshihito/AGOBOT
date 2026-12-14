//! AGO WORLD BOX 経済ブリッジ（Bot 側ワーカー）のテスト。
//!
//! kv / wallet / 原資ストア / 履歴記録は CirculationCog への注入と同じ
//! シームでフェイクに差し替える（実モジュールは discord / config を
//! import しないため、この環境でもそのまま検証できる）。

use std::collections::HashMap;

use std::collections::HashSet;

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

fn __str_of(v: &serde_json::Value) -> String {
    __xlate_value_str(v)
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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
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

#[allow(dead_code)]
#[derive(Clone)]
struct __XlateObject(std::rc::Rc<()>);
impl __XlateObject {
    fn new() -> Self {
        Self(std::rc::Rc::new(()))
    }
}
impl PartialEq for __XlateObject {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl Eq for __XlateObject {}
impl std::hash::Hash for __XlateObject {
    fn hash<H: std::hash::Hasher>(&self, __state: &mut H) {
        (std::rc::Rc::as_ptr(&self.0) as usize).hash(__state);
    }
}
impl std::fmt::Debug for __XlateObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<object object at {:#x}>",
            std::rc::Rc::as_ptr(&self.0) as usize
        )
    }
}
impl serde::Serialize for __XlateObject {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A bare object() has no JSON representation; absorbed
        // into a Value slot it becomes an empty object (identity
        // is lost, as with any object -> JSON absorption).
        use serde::ser::SerializeMap;
        serializer.serialize_map(Some(0))?.end()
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

// from __future__ import annotations (compile-time only)

// import time (mapped)

// import unittest (mapped)

// project import `core.general.circulation` resolved via crate::

pub const ME: &str = "611111111111111111";

pub const OTHER: &str = "622222222222222222";

pub const NEW_USER_BALANCE: i64 = 10000;

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeKV {
    pub store: Value,
    pub fail_load: bool,
    pub set_calls: i64,
    pub fail_set_call_numbers: HashSet<i64>,
    pub deleted: Vec<String>,
}
impl FakeKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            store: serde_json::Value::Null,
            fail_load: false,
            set_calls: 0i64,
            fail_set_call_numbers: std::collections::HashSet::new(),
            deleted: Vec::new(),
        }
    }
    pub fn new() -> Self {
        Self {
            store: serde_json::Value::Object(vec![].into_iter().collect()),
            fail_load: false,
            set_calls: 0,
            fail_set_call_numbers: std::collections::HashSet::new(),
            deleted: Vec::<String>::new(),
        }
    }
    pub async fn load_all(&self) -> Value {
        if self.fail_load {
            __xlate_raise("ConnectionError", format!("{}", "down"));
        }
        serde_json::to_value(&(self.store)).unwrap_or(serde_json::Value::Null)
    }
    // UNIMPLEMENTED: function `load_one` has unannotated parameter(s): key (tests/test_worldbox_economy.py:33:4)
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value (tests/test_worldbox_economy.py:36:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key (tests/test_worldbox_economy.py:42:4)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeRPCError {
    pub message: String,
}
impl FakeRPCError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for FakeRPCError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeWallet {
    pub balances: HashMap<String, i64>,
    pub change_calls: Vec<(String, i64)>,
    pub none_on_positive: bool,
    pub none_on_positive_once: bool,
    pub transfer_mode: String,
}
impl FakeWallet {
    pub fn __xlate_placeholder() -> Self {
        Self {
            balances: std::collections::HashMap::new(),
            change_calls: Vec::new(),
            none_on_positive: false,
            none_on_positive_once: false,
            transfer_mode: String::new(),
        }
    }
    pub fn __classvar_INSUFFICIENT() -> __XlateObject {
        static DATA: std::sync::OnceLock<__XlateObject> = std::sync::OnceLock::new();
        DATA.get_or_init(|| __XlateObject::new()).clone()
    }
    pub fn new() -> Self {
        Self {
            balances: HashMap::new(),
            change_calls: Vec::<(String, i64)>::new(),
            none_on_positive: false,
            none_on_positive_once: false,
            transfer_mode: "ok".to_string(),
        }
    }
    // UNIMPLEMENTED: function `_change_balance` has unannotated parameter(s): user_id, delta, create_with (tests/test_worldbox_economy.py:63:4)
    // UNIMPLEMENTED: function `_transfer_atomic` has unannotated parameter(s): sender_id, receiver_id, amount (tests/test_worldbox_economy.py:82:4)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeEconomyStore {
    pub pool: i64,
    pub treasury: i64,
    pub pay_calls: i64,
}
impl FakeEconomyStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            pool: 0i64,
            treasury: 0i64,
            pay_calls: 0i64,
        }
    }
    pub fn new(pool: i64, treasury: i64) -> Self {
        Self {
            pool,
            treasury,
            pay_calls: 0,
        }
    }
    pub fn pay_house(&self, amount: i64) -> Value {
        self.pay_calls += 1;
        let mut paid = std::cmp::min(amount, self.pool + self.treasury);
        let mut from_pool = std::cmp::min(self.pool, paid);
        self.pool -= from_pool;
        self.treasury -= paid - from_pool;
        serde_json::Value::Object(
            vec![
                (("paid").to_string(), serde_json::to_value(&(paid)).unwrap()),
                (
                    ("pool").to_string(),
                    serde_json::to_value(&(from_pool)).unwrap(),
                ),
                (
                    ("treasury").to_string(),
                    serde_json::to_value(&(paid - from_pool)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    // UNIMPLEMENTED: function `refund_house` has unannotated parameter(s): breakdown (tests/test_worldbox_economy.py:110:4)
    pub fn add_loss(&self, amount: i64) -> Value {
        let mut pool_part = (((amount as f64) * 0.7) as i64);
        self.pool += pool_part;
        self.treasury += amount - pool_part;
        serde_json::Value::Object(
            vec![
                (
                    ("pool").to_string(),
                    serde_json::to_value(&(pool_part)).unwrap(),
                ),
                (
                    ("treasury").to_string(),
                    serde_json::to_value(&(amount - pool_part)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

pub struct WorkerCase {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl WorkerCase {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestParseOp {
    pub __base: __XlateTestCase,
}
impl TestParseOp {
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
                        "test_accepts_dict_and_json_string" => __xlate_catch(|| {
                            self.test_accepts_dict_and_json_string();
                        }),
                        "test_rejects_broken_values" => __xlate_catch(|| {
                            self.test_rejects_broken_values();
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
    pub fn test_accepts_dict_and_json_string(&mut self) {
        let mut raw = serde_json::Value::Object(
            vec![
                (("id").to_string(), serde_json::to_value(&("op-1")).unwrap()),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (("amount").to_string(), serde_json::to_value(&(10)).unwrap()),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("harvest")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(5)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                match &(crate::core::general::circulation::worldbox_economy::parse_op(&(raw))) {
                    Some(__pyv_2) => __xlate_py_from_json((__pyv_2)),
                    None => __XlatePyVal::Null,
                },
                __XlatePyVal::Str(("kind").to_string()),
            ),
            __XlatePyVal::Str(("earn").to_string()),
            self.__base.long_message,
            None,
        );
        // import json (mapped)
        __xlate_assert_eq(
            __xlate_py_subscript(
                match &(crate::core::general::circulation::worldbox_economy::parse_op(
                    &(serde_json::to_value(&(serde_json::to_string(&raw).unwrap())).unwrap()),
                )) {
                    Some(__pyv_5) => __xlate_py_from_json((__pyv_5)),
                    None => __XlatePyVal::Null,
                },
                __XlatePyVal::Str(("amount").to_string()),
            ),
            __XlatePyVal::Int((10) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_rejects_broken_values(&mut self) {
        let mut base = serde_json::Value::Object(
            vec![
                (("id").to_string(), serde_json::to_value(&("op-1")).unwrap()),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&("x")).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (("amount").to_string(), serde_json::to_value(&(10)).unwrap()),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("r")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(5)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        for patch in vec![
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(("amount").to_string(), serde_json::to_value(&(0)).unwrap())]
                    .into_iter()
                    .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(1000001)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("amount").to_string(),
                    serde_json::to_value(&(1.5)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("kind").to_string(),
                    serde_json::to_value(&("gift")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("discordId").to_string(),
                    serde_json::to_value(&("abc")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(("reason").to_string(), serde_json::to_value(&("")).unwrap())]
                    .into_iter()
                    .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("reason").to_string(),
                    serde_json::to_value(&(("x").repeat((41).max(0) as usize))).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![(
                    ("createdAt").to_string(),
                    serde_json::to_value(&("now")).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
        ] {
            {
                let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                    &({
                        let mut __dict_7 = serde_json::Map::new();
                        match &(base) {
                            serde_json::Value::Object(__dm) => {
                                for (__dk, __dv) in __dm {
                                    __dict_7.insert(__dk.clone(), __dv.clone());
                                }
                            }
                            __other => {
                                __xlate_raise(
                                    "TypeError",
                                    format!(
                                        "'{}' object is not a mapping",
                                        match __other {
                                            serde_json::Value::Null => "NoneType",
                                            serde_json::Value::Bool(_) => "bool",
                                            serde_json::Value::Number(__n) =>
                                                if __n.is_i64() || __n.is_u64() {
                                                    "int"
                                                } else {
                                                    "float"
                                                },
                                            serde_json::Value::String(_) => "str",
                                            serde_json::Value::Array(_) => "list",
                                            serde_json::Value::Object(_) => "dict",
                                        }
                                    ),
                                );
                            }
                        }
                        match &(patch) {
                            serde_json::Value::Object(__dm) => {
                                for (__dk, __dv) in __dm {
                                    __dict_7.insert(__dk.clone(), __dv.clone());
                                }
                            }
                            __other => {
                                __xlate_raise(
                                    "TypeError",
                                    format!(
                                        "'{}' object is not a mapping",
                                        match __other {
                                            serde_json::Value::Null => "NoneType",
                                            serde_json::Value::Bool(_) => "bool",
                                            serde_json::Value::Number(__n) =>
                                                if __n.is_i64() || __n.is_u64() {
                                                    "int"
                                                } else {
                                                    "float"
                                                },
                                            serde_json::Value::String(_) => "str",
                                            serde_json::Value::Array(_) => "list",
                                            serde_json::Value::Object(_) => "dict",
                                        }
                                    ),
                                );
                            }
                        }
                        serde_json::Value::Object(__dict_7)
                    }),
                )) {
                    Some(__pyv_8) => __xlate_py_from_json((__pyv_8)),
                    None => __XlatePyVal::Null,
                };
                if !matches!(__v, __XlatePyVal::Null) {
                    __xlate_assert_fail(
                        self.__base.long_message,
                        format!("{} is not None", __xlate_py_repr(&__v)),
                        Some(__str_of(&patch)),
                    );
                }
            };
        }
        {
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                &(serde_json::Value::String(("壊れた").to_string())),
            )) {
                Some(__pyv_10) => __xlate_py_from_json((__pyv_10)),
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
        {
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op({
                let _ = (());
                &serde_json::Value::Null
            })) {
                Some(__pyv_12) => __xlate_py_from_json((__pyv_12)),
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
        let mut transfer = {
            let mut __dict_13 = serde_json::Map::new();
            match &(base) {
                serde_json::Value::Object(__dm) => {
                    for (__dk, __dv) in __dm {
                        __dict_13.insert(__dk.clone(), __dv.clone());
                    }
                }
                __other => {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' object is not a mapping",
                            match __other {
                                serde_json::Value::Null => "NoneType",
                                serde_json::Value::Bool(_) => "bool",
                                serde_json::Value::Number(__n) =>
                                    if __n.is_i64() || __n.is_u64() {
                                        "int"
                                    } else {
                                        "float"
                                    },
                                serde_json::Value::String(_) => "str",
                                serde_json::Value::Array(_) => "list",
                                serde_json::Value::Object(_) => "dict",
                            }
                        ),
                    );
                }
            }
            __dict_13.insert(
                ("kind").to_string(),
                serde_json::to_value(&("transfer")).unwrap(),
            );
            __dict_13.insert(
                ("toDiscordId").to_string(),
                serde_json::to_value(&(ME)).unwrap(),
            );
            serde_json::Value::Object(__dict_13)
        };
        {
            let __v =
                match &(crate::core::general::circulation::worldbox_economy::parse_op(&(transfer)))
                {
                    Some(__pyv_15) => __xlate_py_from_json((__pyv_15)),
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
        {
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                &({
                    let mut __dict_17 = serde_json::Map::new();
                    match &(base) {
                        serde_json::Value::Object(__dm) => {
                            for (__dk, __dv) in __dm {
                                __dict_17.insert(__dk.clone(), __dv.clone());
                            }
                        }
                        __other => {
                            __xlate_raise(
                                "TypeError",
                                format!(
                                    "'{}' object is not a mapping",
                                    match __other {
                                        serde_json::Value::Null => "NoneType",
                                        serde_json::Value::Bool(_) => "bool",
                                        serde_json::Value::Number(__n) =>
                                            if __n.is_i64() || __n.is_u64() {
                                                "int"
                                            } else {
                                                "float"
                                            },
                                        serde_json::Value::String(_) => "str",
                                        serde_json::Value::Array(_) => "list",
                                        serde_json::Value::Object(_) => "dict",
                                    }
                                ),
                            );
                        }
                    }
                    __dict_17.insert(
                        ("kind").to_string(),
                        serde_json::to_value(&("steal")).unwrap(),
                    );
                    serde_json::Value::Object(__dict_17)
                }),
            )) {
                Some(__pyv_18) => __xlate_py_from_json((__pyv_18)),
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
        {
            let __v = match &(crate::core::general::circulation::worldbox_economy::parse_op(
                &({
                    let mut __dict_20 = serde_json::Map::new();
                    match &(base) {
                        serde_json::Value::Object(__dm) => {
                            for (__dk, __dv) in __dm {
                                __dict_20.insert(__dk.clone(), __dv.clone());
                            }
                        }
                        __other => {
                            __xlate_raise(
                                "TypeError",
                                format!(
                                    "'{}' object is not a mapping",
                                    match __other {
                                        serde_json::Value::Null => "NoneType",
                                        serde_json::Value::Bool(_) => "bool",
                                        serde_json::Value::Number(__n) =>
                                            if __n.is_i64() || __n.is_u64() {
                                                "int"
                                            } else {
                                                "float"
                                            },
                                        serde_json::Value::String(_) => "str",
                                        serde_json::Value::Array(_) => "list",
                                        serde_json::Value::Object(_) => "dict",
                                    }
                                ),
                            );
                        }
                    }
                    __dict_20.insert(
                        ("kind").to_string(),
                        serde_json::to_value(&("steal")).unwrap(),
                    );
                    __dict_20.insert(
                        ("fromDiscordId").to_string(),
                        serde_json::to_value(&(ME)).unwrap(),
                    );
                    serde_json::Value::Object(__dict_20)
                }),
            )) {
                Some(__pyv_21) => __xlate_py_from_json((__pyv_21)),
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
        let mut steal = crate::core::general::circulation::worldbox_economy::parse_op(
            &({
                let mut __dict_22 = serde_json::Map::new();
                match &(base) {
                    serde_json::Value::Object(__dm) => {
                        for (__dk, __dv) in __dm {
                            __dict_22.insert(__dk.clone(), __dv.clone());
                        }
                    }
                    __other => {
                        __xlate_raise(
                            "TypeError",
                            format!(
                                "'{}' object is not a mapping",
                                match __other {
                                    serde_json::Value::Null => "NoneType",
                                    serde_json::Value::Bool(_) => "bool",
                                    serde_json::Value::Number(__n) =>
                                        if __n.is_i64() || __n.is_u64() {
                                            "int"
                                        } else {
                                            "float"
                                        },
                                    serde_json::Value::String(_) => "str",
                                    serde_json::Value::Array(_) => "list",
                                    serde_json::Value::Object(_) => "dict",
                                }
                            ),
                        );
                    }
                }
                __dict_22.insert(
                    ("kind").to_string(),
                    serde_json::to_value(&("steal")).unwrap(),
                );
                __dict_22.insert(
                    ("fromDiscordId").to_string(),
                    serde_json::to_value(&(OTHER)).unwrap(),
                );
                serde_json::Value::Object(__dict_22)
            }),
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                match &(steal) {
                    Some(__pyv_25) => __xlate_py_from_json((__pyv_25)),
                    None => __XlatePyVal::Null,
                },
                __XlatePyVal::Str(("fromDiscordId").to_string()),
            ),
            __XlatePyVal::Str((OTHER).to_string()),
            self.__base.long_message,
            None,
        );
    }
}

pub struct TestSpend {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestSpend {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_spend_success" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_spend_success()).await;
                            });
                        }),
                        "test_spend_insufficient_funds" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_spend_insufficient_funds()).await;
                            });
                        }),
                        "test_idempotent_rerun" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_idempotent_rerun()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "test_spend_success" => {
                            __xlate_catch_future(async {
                                (self.test_spend_success()).await;
                            })
                            .await
                        }
                        "test_spend_insufficient_funds" => {
                            __xlate_catch_future(async {
                                (self.test_spend_insufficient_funds()).await;
                            })
                            .await
                        }
                        "test_idempotent_rerun" => {
                            __xlate_catch_future(async {
                                (self.test_idempotent_rerun()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub async fn test_spend_success(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("appliedAt").to_string()),
            __xlate_py_from_json(&(record)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("claim").to_string()),
            __xlate_py_from_json(&(record)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_28| {
                        let __pyt_29 = (__pyv_28);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_29.0).to_string()),
                            __XlatePyVal::Str((&__pyt_29.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_29.2)) as i128),
                            __XlatePyVal::Str((&__pyt_29.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Str(("WORLD_BOX").to_string()),
                __XlatePyVal::Int((300) as i128),
                __XlatePyVal::Str(("build_house").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_spend_insufficient_funds(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_32| {
                        let __pyt_33 = (__pyv_32);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_33.0).to_string()),
                            __XlatePyVal::Str((&__pyt_33.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_33.2)) as i128),
                            __XlatePyVal::Str((&__pyt_33.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_idempotent_rerun(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.wallet.change_calls)
                        .iter()
                        .map(|__pyv_38| {
                            let __pyt_39 = (__pyv_38);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_39.0).to_string()),
                                __XlatePyVal::Int((*(&__pyt_39.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestEarn {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestEarn {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_earn_full_payout" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_full_payout()).await;
                            });
                        }),
                        "test_earn_capped_by_bankroll" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_capped_by_bankroll()).await;
                            });
                        }),
                        "test_earn_zero_bankroll_records_zero" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_zero_bankroll_records_zero()).await;
                            });
                        }),
                        "test_earn_credit_failure_refunds_house" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_credit_failure_refunds_house()).await;
                            });
                        }),
                        "test_earn_reason_whitelist" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_reason_whitelist()).await;
                            });
                        }),
                        "test_earn_shop_sale_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_shop_sale_reason()).await;
                            });
                        }),
                        "test_earn_token_sell_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_token_sell_reason()).await;
                            });
                        }),
                        "test_earn_arena_pvp_prize_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_arena_pvp_prize_reason()).await;
                            });
                        }),
                        "test_earn_arena_tournament_prize_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_arena_tournament_prize_reason()).await;
                            });
                        }),
                        "test_earn_arena_tournament_refund_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_arena_tournament_refund_reason()).await;
                            });
                        }),
                        "test_earn_arena_pvp_fee_refund_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_arena_pvp_fee_refund_reason()).await;
                            });
                        }),
                        "test_earn_casino_tournament_prize_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_casino_tournament_prize_reason()).await;
                            });
                        }),
                        "test_earn_casino_tournament_refund_reason" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_casino_tournament_refund_reason()).await;
                            });
                        }),
                        "test_earn_work_reason_rejected" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_earn_work_reason_rejected()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "test_earn_full_payout" => {
                            __xlate_catch_future(async {
                                (self.test_earn_full_payout()).await;
                            })
                            .await
                        }
                        "test_earn_capped_by_bankroll" => {
                            __xlate_catch_future(async {
                                (self.test_earn_capped_by_bankroll()).await;
                            })
                            .await
                        }
                        "test_earn_zero_bankroll_records_zero" => {
                            __xlate_catch_future(async {
                                (self.test_earn_zero_bankroll_records_zero()).await;
                            })
                            .await
                        }
                        "test_earn_credit_failure_refunds_house" => {
                            __xlate_catch_future(async {
                                (self.test_earn_credit_failure_refunds_house()).await;
                            })
                            .await
                        }
                        "test_earn_reason_whitelist" => {
                            __xlate_catch_future(async {
                                (self.test_earn_reason_whitelist()).await;
                            })
                            .await
                        }
                        "test_earn_shop_sale_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_shop_sale_reason()).await;
                            })
                            .await
                        }
                        "test_earn_token_sell_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_token_sell_reason()).await;
                            })
                            .await
                        }
                        "test_earn_arena_pvp_prize_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_arena_pvp_prize_reason()).await;
                            })
                            .await
                        }
                        "test_earn_arena_tournament_prize_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_arena_tournament_prize_reason()).await;
                            })
                            .await
                        }
                        "test_earn_arena_tournament_refund_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_arena_tournament_refund_reason()).await;
                            })
                            .await
                        }
                        "test_earn_arena_pvp_fee_refund_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_arena_pvp_fee_refund_reason()).await;
                            })
                            .await
                        }
                        "test_earn_casino_tournament_prize_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_casino_tournament_prize_reason()).await;
                            })
                            .await
                        }
                        "test_earn_casino_tournament_refund_reason" => {
                            __xlate_catch_future(async {
                                (self.test_earn_casino_tournament_refund_reason()).await;
                            })
                            .await
                        }
                        "test_earn_work_reason_rejected" => {
                            __xlate_catch_future(async {
                                (self.test_earn_work_reason_rejected()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub async fn test_earn_full_payout(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("harvest").to_string()),
            ),
        ]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((800) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __XlatePyVal::Int((NEW_USER_BALANCE) as i128),
                __XlatePyVal::Int((800) as i128),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((4200) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_42| {
                        let __pyt_43 = (__pyv_42);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_43.0).to_string()),
                            __XlatePyVal::Str((&__pyt_43.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_43.2)) as i128),
                            __XlatePyVal::Str((&__pyt_43.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str(("WORLD_BOX").to_string()),
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Int((800) as i128),
                __XlatePyVal::Str(("harvest").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_capped_by_bankroll(&mut self) {
        self.store.pool = 100;
        self.store.treasury = 50;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("arena_prize").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((150) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __XlatePyVal::Int((NEW_USER_BALANCE) as i128),
                __XlatePyVal::Int((150) as i128),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((self.store.pool) as i128),
                __XlatePyVal::Int((self.store.treasury) as i128),
            ]),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((0) as i128),
                __XlatePyVal::Int((0) as i128),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_zero_bankroll_records_zero(&mut self) {
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("harvest").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_46| {
                        let __pyt_47 = (__pyv_46);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_47.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_47.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_50| {
                        let __pyt_51 = (__pyv_50);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_51.0).to_string()),
                            __XlatePyVal::Str((&__pyt_51.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_51.2)) as i128),
                            __XlatePyVal::Str((&__pyt_51.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_credit_failure_refunds_house(&mut self) {
        self.store.pool = 5000;
        self.wallet.none_on_positive = true;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("harvest").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("credit_failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((5000) as i128),
            self.__base.long_message,
            Some(format!("{}", "原資は refund_house で戻る")),
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_54| {
                        let __pyt_55 = (__pyv_54);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_55.0).to_string()),
                            __XlatePyVal::Str((&__pyt_55.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_55.2)) as i128),
                            __XlatePyVal::Str((&__pyt_55.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_reason_whitelist(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("cheat").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("invalid_reason").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pay_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_shop_sale_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(120)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("shop_sale").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((120) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_token_sell_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(300)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("token_sell").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_arena_pvp_prize_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(240)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("arena_pvp_prize").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((240) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_arena_tournament_prize_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(1600)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("arena_tournament_prize").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((1600) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_arena_tournament_refund_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(200)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("arena_tournament_refund").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((200) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_arena_pvp_fee_refund_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(100)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("arena_pvp_fee_refund").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_casino_tournament_prize_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(800)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("casino_tournament_prize").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((800) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_casino_tournament_refund_reason(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(200)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("casino_tournament_refund").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((200) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_earn_work_reason_rejected(&mut self) {
        self.store.pool = 5000;
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("earn").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(120)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("work").to_string()),
            ),
        ]));
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("invalid_reason").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pay_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestTransfer {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestTransfer {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "add_transfer" => __xlate_catch(|| {
                            self.add_transfer(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_transfer_via_rpc" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_transfer_via_rpc()).await;
                            });
                        }),
                        "test_transfer_rpc_unavailable_falls_back" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_transfer_rpc_unavailable_falls_back()).await;
                            });
                        }),
                        "test_transfer_insufficient_in_fallback" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_transfer_insufficient_in_fallback()).await;
                            });
                        }),
                        "test_transfer_rpc_error_fails_without_moving" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_transfer_rpc_error_fails_without_moving()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "add_transfer" => __xlate_catch(|| {
                            self.add_transfer(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_transfer_via_rpc" => {
                            __xlate_catch_future(async {
                                (self.test_transfer_via_rpc()).await;
                            })
                            .await
                        }
                        "test_transfer_rpc_unavailable_falls_back" => {
                            __xlate_catch_future(async {
                                (self.test_transfer_rpc_unavailable_falls_back()).await;
                            })
                            .await
                        }
                        "test_transfer_insufficient_in_fallback" => {
                            __xlate_catch_future(async {
                                (self.test_transfer_insufficient_in_fallback()).await;
                            })
                            .await
                        }
                        "test_transfer_rpc_error_fails_without_moving" => {
                            __xlate_catch_future(async {
                                (self.test_transfer_rpc_error_fails_without_moving()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub fn add_transfer(&mut self, amount: i64) -> Value {
        self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("transfer").to_string()),
            ),
            (
                "amount".to_string(),
                serde_json::to_value(&(amount)).unwrap(),
            ),
            (
                "reason".to_string(),
                serde_json::Value::String(("transfer").to_string()),
            ),
            (
                "toDiscordId".to_string(),
                serde_json::Value::String((OTHER).to_string()),
            ),
        ]))
    }
    pub async fn test_transfer_via_rpc(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_transfer(400);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((400) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((600) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(OTHER)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", OTHER)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((400) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_58| {
                        let __pyt_59 = (__pyv_58);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_59.0).to_string()),
                            __XlatePyVal::Str((&__pyt_59.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_59.2)) as i128),
                            __XlatePyVal::Str((&__pyt_59.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Str((OTHER).to_string()),
                __XlatePyVal::Int((400) as i128),
                __XlatePyVal::Str(("transfer").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_transfer_rpc_unavailable_falls_back(&mut self) {
        for mode in {
            let __t = (("rpc_down".to_string(), "rpc_42883".to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            self.setUp();
            self.wallet.transfer_mode = mode.clone();
            self.wallet.balances.insert(ME.to_string(), 1000);
            let mut op = self.add_transfer(400);
            (self.worker.poll_once()).await;
            __xlate_assert_eq(
                __xlate_py_subscript(
                    __xlate_py_from_json(
                        &(self.record(__str_of(
                            &((op)
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()),
                        ))),
                    ),
                    __XlatePyVal::Str(("status").to_string()),
                ),
                __XlatePyVal::Str(("done").to_string()),
                self.__base.long_message,
                Some(format!("{}", mode)),
            );
            __xlate_assert_eq(
                __XlatePyVal::Int(
                    (self
                        .wallet
                        .balances
                        .get(OTHER)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", OTHER)))
                        .clone()) as i128,
                ),
                __xlate_py_binop(
                    "+",
                    __XlatePyVal::Int((NEW_USER_BALANCE) as i128),
                    __XlatePyVal::Int((400) as i128),
                ),
                self.__base.long_message,
                Some(format!("{}", mode)),
            );
        }
    }
    pub async fn test_transfer_insufficient_in_fallback(&mut self) {
        self.wallet.transfer_mode = "rpc_down".to_string();
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_transfer(400);
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str((OTHER).to_string()),
            __XlatePyVal::Dict(
                (self.wallet.balances)
                    .iter()
                    .map(|(__pyk_62, __pyv_63)| {
                        (
                            __XlatePyVal::Str((__pyk_62).to_string()),
                            __XlatePyVal::Int((*(__pyv_63)) as i128),
                        )
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_66| {
                        let __pyt_67 = (__pyv_66);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_67.0).to_string()),
                            __XlatePyVal::Str((&__pyt_67.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_67.2)) as i128),
                            __XlatePyVal::Str((&__pyt_67.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_transfer_rpc_error_fails_without_moving(&mut self) {
        self.wallet.transfer_mode = "boom".to_string();
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_transfer(400);
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("transfer_failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str((OTHER).to_string()),
            __XlatePyVal::Dict(
                (self.wallet.balances)
                    .iter()
                    .map(|(__pyk_70, __pyv_71)| {
                        (
                            __XlatePyVal::Str((__pyk_70).to_string()),
                            __XlatePyVal::Int((*(__pyv_71)) as i128),
                        )
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestSteal {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestSteal {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "add_steal" => __xlate_catch(|| {
                            self.add_steal(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_steal_moves_from_victim_to_actor" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_steal_moves_from_victim_to_actor()).await;
                            });
                        }),
                        "test_steal_capped_by_victim_balance" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_steal_capped_by_victim_balance()).await;
                            });
                        }),
                        "test_steal_zero_balance_records_zero" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_steal_zero_balance_records_zero()).await;
                            });
                        }),
                        "test_steal_actor_created_with_starting_balance" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_steal_actor_created_with_starting_balance()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "add_steal" => __xlate_catch(|| {
                            self.add_steal(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_steal_moves_from_victim_to_actor" => {
                            __xlate_catch_future(async {
                                (self.test_steal_moves_from_victim_to_actor()).await;
                            })
                            .await
                        }
                        "test_steal_capped_by_victim_balance" => {
                            __xlate_catch_future(async {
                                (self.test_steal_capped_by_victim_balance()).await;
                            })
                            .await
                        }
                        "test_steal_zero_balance_records_zero" => {
                            __xlate_catch_future(async {
                                (self.test_steal_zero_balance_records_zero()).await;
                            })
                            .await
                        }
                        "test_steal_actor_created_with_starting_balance" => {
                            __xlate_catch_future(async {
                                (self.test_steal_actor_created_with_starting_balance()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub fn add_steal(&mut self, amount: i64) -> Value {
        self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("steal").to_string()),
            ),
            (
                "amount".to_string(),
                serde_json::to_value(&(amount)).unwrap(),
            ),
            (
                "reason".to_string(),
                serde_json::Value::String(("steal").to_string()),
            ),
            (
                "fromDiscordId".to_string(),
                serde_json::Value::String((OTHER).to_string()),
            ),
        ]))
    }
    pub async fn test_steal_moves_from_victim_to_actor(&mut self) {
        self.wallet.balances.insert(OTHER.to_string(), 400);
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_steal(50);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((50) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(OTHER)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", OTHER)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((350) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((150) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_74| {
                        let __pyt_75 = (__pyv_74);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_75.0).to_string()),
                            __XlatePyVal::Str((&__pyt_75.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_75.2)) as i128),
                            __XlatePyVal::Str((&__pyt_75.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str((OTHER).to_string()),
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Int((50) as i128),
                __XlatePyVal::Str(("steal").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_steal_capped_by_victim_balance(&mut self) {
        self.wallet.balances.insert(OTHER.to_string(), 30);
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_steal(50);
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((30) as i128),
            self.__base.long_message,
            Some(format!("{}", "被害者の残高が上限")),
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(OTHER)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", OTHER)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((130) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_78| {
                        let __pyt_79 = (__pyv_78);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_79.0).to_string()),
                            __XlatePyVal::Str((&__pyt_79.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_79.2)) as i128),
                            __XlatePyVal::Str((&__pyt_79.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str((OTHER).to_string()),
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Int((30) as i128),
                __XlatePyVal::Str(("steal").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_steal_zero_balance_records_zero(&mut self) {
        let mut op = self.add_steal(50);
        (self.worker.poll_once()).await;
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_82| {
                        let __pyt_83 = (__pyv_82);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_83.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_83.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_86| {
                        let __pyt_87 = (__pyv_86);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_87.0).to_string()),
                            __XlatePyVal::Str((&__pyt_87.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_87.2)) as i128),
                            __XlatePyVal::Str((&__pyt_87.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_steal_actor_created_with_starting_balance(&mut self) {
        self.wallet.balances.insert(OTHER.to_string(), 400);
        let mut op = self.add_steal(50);
        (self.worker.poll_once()).await;
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __XlatePyVal::Int((NEW_USER_BALANCE) as i128),
                __XlatePyVal::Int((50) as i128),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((50) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestGamble {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestGamble {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "gamble_op" => __xlate_catch(|| {
                            self.gamble_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_gamble_loss_recycles_bet" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_loss_recycles_bet()).await;
                            });
                        }),
                        "test_gamble_win_pays_profit_from_bankroll" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_win_pays_profit_from_bankroll()).await;
                            });
                        }),
                        "test_gamble_win_capped_by_bankroll" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_win_capped_by_bankroll()).await;
                            });
                        }),
                        "test_gamble_insufficient_funds_pays_nothing" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_insufficient_funds_pays_nothing()).await;
                            });
                        }),
                        "test_gamble_reason_whitelist" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_reason_whitelist()).await;
                            });
                        }),
                        "test_gamble_missing_payout_is_invalid_op" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_missing_payout_is_invalid_op()).await;
                            });
                        }),
                        "test_gamble_credit_failure_refunds_bet_and_house" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_gamble_credit_failure_refunds_bet_and_house()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "gamble_op" => __xlate_catch(|| {
                            self.gamble_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_gamble_loss_recycles_bet" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_loss_recycles_bet()).await;
                            })
                            .await
                        }
                        "test_gamble_win_pays_profit_from_bankroll" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_win_pays_profit_from_bankroll()).await;
                            })
                            .await
                        }
                        "test_gamble_win_capped_by_bankroll" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_win_capped_by_bankroll()).await;
                            })
                            .await
                        }
                        "test_gamble_insufficient_funds_pays_nothing" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_insufficient_funds_pays_nothing()).await;
                            })
                            .await
                        }
                        "test_gamble_reason_whitelist" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_reason_whitelist()).await;
                            })
                            .await
                        }
                        "test_gamble_missing_payout_is_invalid_op" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_missing_payout_is_invalid_op()).await;
                            })
                            .await
                        }
                        "test_gamble_credit_failure_refunds_bet_and_house" => {
                            __xlate_catch_future(async {
                                (self.test_gamble_credit_failure_refunds_bet_and_house()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub fn gamble_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        let mut base = serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("gamble")).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("casino_slot")).unwrap(),
                ),
                (("payout").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (base)
                        .as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        todo!("UNIMPLEMENTED: keyword arguments are not supported")
    }
    pub async fn test_gamble_loss_recycles_bet(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(0)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((900) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((70) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.treasury) as i128),
            __XlatePyVal::Int((30) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_90| {
                        let __pyt_91 = (__pyv_90);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_91.0).to_string()),
                            __XlatePyVal::Str((&__pyt_91.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_91.2)) as i128),
                            __XlatePyVal::Str((&__pyt_91.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Tuple(vec![
                __XlatePyVal::Str((ME).to_string()),
                __XlatePyVal::Str(
                    (crate::core::general::circulation::worldbox_economy::WORLDBOX_ID).to_string(),
                ),
                __XlatePyVal::Int((100) as i128),
                __XlatePyVal::Str(("casino_slot").to_string()),
            ])]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_win_pays_profit_from_bankroll(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        self.store.pool = 1000;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(350)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((350) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __xlate_py_binop(
                    "-",
                    __XlatePyVal::Int((1000) as i128),
                    __XlatePyVal::Int((100) as i128),
                ),
                __XlatePyVal::Int((350) as i128),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __xlate_py_binop(
                "-",
                __XlatePyVal::Int((1000) as i128),
                __XlatePyVal::Int((250) as i128),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_win_capped_by_bankroll(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        self.store.pool = 40;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(350)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((140) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __xlate_py_binop(
                    "-",
                    __XlatePyVal::Int((1000) as i128),
                    __XlatePyVal::Int((100) as i128),
                ),
                __XlatePyVal::Int((140) as i128),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_insufficient_funds_pays_nothing(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 50);
        self.store.pool = 1000;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(30000)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((50) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_94| {
                        let __pyt_95 = (__pyv_94);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_95.0).to_string()),
                            __XlatePyVal::Str((&__pyt_95.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_95.2)) as i128),
                            __XlatePyVal::Str((&__pyt_95.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_reason_whitelist(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.gamble_op(HashMap::from([
            (
                "reason".to_string(),
                serde_json::Value::String(("cheat").to_string()),
            ),
            ("payout".to_string(), serde_json::to_value(&(0)).unwrap()),
        ]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("invalid_reason").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_missing_payout_is_invalid_op(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("gamble").to_string()),
            ),
            ("amount".to_string(), serde_json::to_value(&(100)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("casino_slot").to_string()),
            ),
        ]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("invalid_op").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_gamble_credit_failure_refunds_bet_and_house(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        self.store.pool = 1000;
        self.wallet.none_on_positive_once = true;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(350)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("credit_failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestGamblePrepaid {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestGamblePrepaid {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "gamble_op" => __xlate_catch(|| {
                            self.gamble_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_prepaid_loss_recycles_without_debit" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_prepaid_loss_recycles_without_debit()).await;
                            });
                        }),
                        "test_prepaid_win_pays_stake_and_profit" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_prepaid_win_pays_stake_and_profit()).await;
                            });
                        }),
                        "test_prepaid_partial_return_recycles_difference" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_prepaid_partial_return_recycles_difference()).await;
                            });
                        }),
                        "test_prepaid_new_reasons_accepted" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_prepaid_new_reasons_accepted()).await;
                            });
                        }),
                        "test_prepaid_credit_failure_does_not_refund_bet" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_prepaid_credit_failure_does_not_refund_bet()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "gamble_op" => __xlate_catch(|| {
                            self.gamble_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_prepaid_loss_recycles_without_debit" => {
                            __xlate_catch_future(async {
                                (self.test_prepaid_loss_recycles_without_debit()).await;
                            })
                            .await
                        }
                        "test_prepaid_win_pays_stake_and_profit" => {
                            __xlate_catch_future(async {
                                (self.test_prepaid_win_pays_stake_and_profit()).await;
                            })
                            .await
                        }
                        "test_prepaid_partial_return_recycles_difference" => {
                            __xlate_catch_future(async {
                                (self.test_prepaid_partial_return_recycles_difference()).await;
                            })
                            .await
                        }
                        "test_prepaid_new_reasons_accepted" => {
                            __xlate_catch_future(async {
                                (self.test_prepaid_new_reasons_accepted()).await;
                            })
                            .await
                        }
                        "test_prepaid_credit_failure_does_not_refund_bet" => {
                            __xlate_catch_future(async {
                                (self.test_prepaid_credit_failure_does_not_refund_bet()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub fn gamble_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        let mut base = serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("gamble")).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("casino_double")).unwrap(),
                ),
                (("payout").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("prepaid").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (base)
                        .as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        todo!("UNIMPLEMENTED: keyword arguments are not supported")
    }
    pub async fn test_prepaid_loss_recycles_without_debit(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 900);
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(0)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((900) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((70) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.treasury) as i128),
            __XlatePyVal::Int((30) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.history)
                    .iter()
                    .map(|__pyv_98| {
                        let __pyt_99 = (__pyv_98);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_99.0).to_string()),
                            __XlatePyVal::Str((&__pyt_99.1).to_string()),
                            __XlatePyVal::Int((*(&__pyt_99.2)) as i128),
                            __XlatePyVal::Str((&__pyt_99.3).to_string()),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_prepaid_win_pays_stake_and_profit(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 900);
        self.store.pool = 1000;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(250)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((250) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "+",
                __XlatePyVal::Int((900) as i128),
                __XlatePyVal::Int((250) as i128),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __xlate_py_binop(
                "-",
                __XlatePyVal::Int((1000) as i128),
                __XlatePyVal::Int((150) as i128),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_prepaid_partial_return_recycles_difference(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 900);
        let mut op = self.gamble_op(HashMap::from([
            ("amount".to_string(), serde_json::to_value(&(100)).unwrap()),
            ("payout".to_string(), serde_json::to_value(&(30)).unwrap()),
            (
                "reason".to_string(),
                serde_json::Value::String(("casino_slot7").to_string()),
            ),
        ]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((30) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((930) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((49) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.treasury) as i128),
            __XlatePyVal::Int((21) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_prepaid_new_reasons_accepted(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        for reason in {
            let __t = ((
                "casino_dice".to_string(),
                "casino_slot7".to_string(),
                "casino_blackjack".to_string(),
                "casino_double".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        } {
            let mut op = self.gamble_op(HashMap::from([
                (
                    "reason".to_string(),
                    serde_json::to_value(&(reason)).unwrap(),
                ),
                ("payout".to_string(), serde_json::to_value(&(0)).unwrap()),
            ]));
            __xlate_assert_eq(
                __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
                __XlatePyVal::Int((1) as i128),
                self.__base.long_message,
                None,
            );
            __xlate_assert_eq(
                __xlate_py_subscript(
                    __xlate_py_from_json(
                        &(self.record(__str_of(
                            &((op)
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()),
                        ))),
                    ),
                    __XlatePyVal::Str(("status").to_string()),
                ),
                __XlatePyVal::Str(("done").to_string()),
                self.__base.long_message,
                Some(format!("{}", reason)),
            );
        }
    }
    pub async fn test_prepaid_credit_failure_does_not_refund_bet(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 900);
        self.store.pool = 1000;
        self.wallet.none_on_positive_once = true;
        let mut op = self.gamble_op(HashMap::from([(
            "payout".to_string(),
            serde_json::to_value(&(250)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = self.record(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("credit_failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((900) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.store.pool) as i128),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestQueueBehavior {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub wallet_available: bool,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestQueueBehavior {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), wallet_available: false, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_invalid_ops_are_tombstoned_and_queue_drains" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_invalid_ops_are_tombstoned_and_queue_drains()).await;
                            });
                        }),
                        "test_non_pending_records_are_untouched" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_non_pending_records_are_untouched()).await;
                            });
                        }),
                        "test_kv_failure_returns_zero_and_recovers" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_kv_failure_returns_zero_and_recovers()).await;
                            });
                        }),
                        "test_wallet_missing_leaves_ops_pending" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_wallet_missing_leaves_ops_pending()).await;
                            });
                        }),
                        "test_wallet_provider_raising_is_absorbed" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_wallet_provider_raising_is_absorbed()).await;
                            });
                        }),
                        "test_batch_is_bounded" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_batch_is_bounded()).await;
                            });
                        }),
                        "test_fresh_claim_blocks_and_stale_claim_reclaims" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_fresh_claim_blocks_and_stale_claim_reclaims()).await;
                            });
                        }),
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
                        "test_invalid_ops_are_tombstoned_and_queue_drains" => {
                            __xlate_catch_future(async {
                                (self.test_invalid_ops_are_tombstoned_and_queue_drains()).await;
                            })
                            .await
                        }
                        "test_non_pending_records_are_untouched" => {
                            __xlate_catch_future(async {
                                (self.test_non_pending_records_are_untouched()).await;
                            })
                            .await
                        }
                        "test_kv_failure_returns_zero_and_recovers" => {
                            __xlate_catch_future(async {
                                (self.test_kv_failure_returns_zero_and_recovers()).await;
                            })
                            .await
                        }
                        "test_wallet_missing_leaves_ops_pending" => {
                            __xlate_catch_future(async {
                                (self.test_wallet_missing_leaves_ops_pending()).await;
                            })
                            .await
                        }
                        "test_wallet_provider_raising_is_absorbed" => {
                            __xlate_catch_future(async {
                                (self.test_wallet_provider_raising_is_absorbed()).await;
                            })
                            .await
                        }
                        "test_batch_is_bounded" => {
                            __xlate_catch_future(async {
                                (self.test_batch_is_bounded()).await;
                            })
                            .await
                        }
                        "test_fresh_claim_blocks_and_stale_claim_reclaims" => {
                            __xlate_catch_future(async {
                                (self.test_fresh_claim_blocks_and_stale_claim_reclaims()).await;
                            })
                            .await
                        }
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "record" => __xlate_catch(|| {
                            self.record(todo!("UNIMPLEMENTED: cleanup method argument"));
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
    pub async fn test_invalid_ops_are_tombstoned_and_queue_drains(&mut self) {
        self.kv.store["garbage"] = serde_json::to_value(&("読めない値")).unwrap();
        self.kv.store["broken"] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("id").to_string(),
                        serde_json::to_value(&("broken")).unwrap(),
                    ),
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("pending")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut good = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(50)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __XlatePyVal::Str(("garbage").to_string()),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __XlatePyVal::Str(("garbage").to_string()),
                ),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("invalid_op").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __XlatePyVal::Str(("broken").to_string()),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((good)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_non_pending_records_are_untouched(&mut self) {
        let mut done = self.add_op(HashMap::from([(
            "status".to_string(),
            serde_json::Value::String(("done").to_string()),
        )]));
        let mut failed = self.add_op(HashMap::from([(
            "status".to_string(),
            serde_json::Value::String(("failed").to_string()),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((done)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((failed)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_102| {
                        let __pyt_103 = (__pyv_102);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_103.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_103.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_kv_failure_returns_zero_and_recovers(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(10)).unwrap(),
        )]));
        self.kv.fail_load = true;
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        self.kv.fail_load = false;
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_wallet_missing_leaves_ops_pending(&mut self) {
        self.wallet_available = false;
        let mut op = self.add_op(HashMap::new());
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_wallet_provider_raising_is_absorbed(&mut self) {
        fn boom() {
            __xlate_raise("RuntimeError", format!("{}", "WalletCog not loaded"));
        }
        self.worker._wallet_provider = boom;
        let mut op = self.add_op(HashMap::new());
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        self.worker._wallet_provider = || self.wallet;
        self.wallet.balances.insert(ME.to_string(), 1000);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((op)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_batch_is_bounded(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 10000000);
        for _ in 0..crate::core::general::circulation::worldbox_economy::MAX_BATCH + 3 {
            self.add_op(HashMap::from([(
                "amount".to_string(),
                serde_json::to_value(&(1)).unwrap(),
            )]));
        }
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int(
                (crate::core::general::circulation::worldbox_economy::MAX_BATCH) as i128,
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_fresh_claim_blocks_and_stale_claim_reclaims(&mut self) {
        let mut now_ms = ((std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
            * 1000.0) as i64);
        let mut fresh = self.add_op(HashMap::new());
        fresh["claim"] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("token").to_string(),
                        serde_json::to_value(&("someone-else")).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(now_ms)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.wallet.balances.insert(ME.to_string(), 1000);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((fresh)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        fresh["claim"] = serde_json::to_value(&(serde_json::Value::Object(vec![(("token").to_string(), serde_json::to_value(&("someone-else")).unwrap()), (("at").to_string(), serde_json::to_value(&(now_ms - ((crate::core::general::circulation::worldbox_economy::CLAIM_STALE_SECONDS * 1000.0) as i64) - 1000)).unwrap())].into_iter().collect()))).unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &(self.record(__str_of(
                        &((fresh)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    ))),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn setUp(&mut self) {
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        self.wallet_available = true;
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:131:8)
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:134:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || {
                    if self.wallet_available {
                        Some(self.wallet)
                    } else {
                        {
                            let _ = (());
                            None
                        }
                    }
                },
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-test", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn record(&mut self, op_id: String) -> Value {
        (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone()
    }
}

pub struct TestAppliedLedger {
    pub __base: __XlateTestCase,
    pub kv: FakeKV,
    pub applied: FakeKV,
    pub metrics: FakeKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<(String, String, i64, String)>,
    pub _record: Option<Value>,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestAppliedLedger {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), _record: None, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: FakeKV::__xlate_placeholder(), applied: FakeKV::__xlate_placeholder(), metrics: FakeKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), _record: None, worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_age_claim" => __xlate_catch(|| {
                            self._age_claim(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_result_write_failure_does_not_double_apply" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_result_write_failure_does_not_double_apply()).await;
                            });
                        }),
                        "test_applied_ledger_restores_done_without_reapplying" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_applied_ledger_restores_done_without_reapplying())
                                        .await;
                                });
                            })
                        }
                        "test_applied_ledger_with_metric_recorded_skips_metric" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_applied_ledger_with_metric_recorded_skips_metric())
                                        .await;
                                });
                            })
                        }
                        "test_applying_only_becomes_apply_uncertain" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_applying_only_becomes_apply_uncertain()).await;
                            });
                        }),
                        "test_failed_ledger_rewrites_failed_without_reapplying" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_failed_ledger_rewrites_failed_without_reapplying())
                                        .await;
                                });
                            })
                        }
                        "test_normal_flow_writes_applied_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_normal_flow_writes_applied_ledger()).await;
                            });
                        }),
                        "test_failed_op_writes_failed_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_failed_op_writes_failed_ledger()).await;
                            });
                        }),
                        "test_applying_write_failure_blocks_apply" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_applying_write_failure_blocks_apply()).await;
                            });
                        }),
                        "test_terminal_ops_prune_their_ledger" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_terminal_ops_prune_their_ledger()).await;
                            });
                        }),
                        "test_worker_without_applied_kv_keeps_old_behavior" => {
                            __xlate_catch(|| {
                                __xlate_block_on(async {
                                    (self.test_worker_without_applied_kv_keeps_old_behavior())
                                        .await;
                                });
                            })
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
    pub async fn __xlate_run_cleanups_async(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_age_claim" => __xlate_catch(|| {
                            self._age_claim(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_result_write_failure_does_not_double_apply" => {
                            __xlate_catch_future(async {
                                (self.test_result_write_failure_does_not_double_apply()).await;
                            })
                            .await
                        }
                        "test_applied_ledger_restores_done_without_reapplying" => {
                            __xlate_catch_future(async {
                                (self.test_applied_ledger_restores_done_without_reapplying()).await;
                            })
                            .await
                        }
                        "test_applied_ledger_with_metric_recorded_skips_metric" => {
                            __xlate_catch_future(async {
                                (self.test_applied_ledger_with_metric_recorded_skips_metric())
                                    .await;
                            })
                            .await
                        }
                        "test_applying_only_becomes_apply_uncertain" => {
                            __xlate_catch_future(async {
                                (self.test_applying_only_becomes_apply_uncertain()).await;
                            })
                            .await
                        }
                        "test_failed_ledger_rewrites_failed_without_reapplying" => {
                            __xlate_catch_future(async {
                                (self.test_failed_ledger_rewrites_failed_without_reapplying())
                                    .await;
                            })
                            .await
                        }
                        "test_normal_flow_writes_applied_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_normal_flow_writes_applied_ledger()).await;
                            })
                            .await
                        }
                        "test_failed_op_writes_failed_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_failed_op_writes_failed_ledger()).await;
                            })
                            .await
                        }
                        "test_applying_write_failure_blocks_apply" => {
                            __xlate_catch_future(async {
                                (self.test_applying_write_failure_blocks_apply()).await;
                            })
                            .await
                        }
                        "test_terminal_ops_prune_their_ledger" => {
                            __xlate_catch_future(async {
                                (self.test_terminal_ops_prune_their_ledger()).await;
                            })
                            .await
                        }
                        "test_worker_without_applied_kv_keeps_old_behavior" => {
                            __xlate_catch_future(async {
                                (self.test_worker_without_applied_kv_keeps_old_behavior()).await;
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
        self.kv = FakeKV::new();
        self.applied = FakeKV::new();
        self.metrics = FakeKV::new();
        self.wallet = FakeWallet::new();
        self.store = FakeEconomyStore::new(0, 0);
        self.history = Vec::<(String, String, i64, String)>::new();
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:708:8)
        self._record = Some(serde_json::to_value(&(record)).unwrap());
        // UNIMPLEMENTED: function `read_balance` has unannotated parameter(s): user_id (tests/test_worldbox_economy.py:713:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || self.wallet,
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                read_balance,
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                &(serde_json::to_value(&(self.applied)).unwrap()),
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-ledger", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(300)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub fn _age_claim(&mut self, op_id: String) {
        let mut record = (self.kv.store)
            .get(op_id.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", op_id.as_str())))
            .clone();
        ((record)
            .get("claim")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "claim")))
            .clone())
        .get("at")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "at")))
        .clone() -= ((crate::core::general::circulation::worldbox_economy::CLAIM_STALE_SECONDS
            * 1000.0) as i64)
            + 1000;
    }
    pub async fn test_result_write_failure_does_not_double_apply(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.kv.fail_set_call_numbers = std::collections::HashSet::from([2]);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.applied.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("applied").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.applied.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        self.kv.fail_set_call_numbers = {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| (__x).as_i64().unwrap())
                .collect::<HashSet<i64>>()
        };
        self._age_claim(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            Some(format!("{}", "二重適用してはいけない")),
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.wallet.change_calls)
                        .iter()
                        .map(|__pyv_108| {
                            let __pyt_109 = (__pyv_108);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_109.0).to_string()),
                                __XlatePyVal::Int((*(&__pyt_109.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.worker._metric_buffer)
                        .iter()
                        .map(|__pyv_114| {
                            let __pyt_115 = (__pyv_114);
                            __XlatePyVal::Tuple(vec![
                                __xlate_py_from_json((&__pyt_115.0)),
                                __XlatePyVal::Int((*(&__pyt_115.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            Some(format!("{}", "計測も二重加算しない")),
        );
    }
    pub async fn test_applied_ledger_restores_done_without_reapplying(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_118| {
                        let __pyt_119 = (__pyv_118);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_119.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_119.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.worker._metric_buffer)
                        .iter()
                        .map(|__pyv_124| {
                            let __pyt_125 = (__pyv_124);
                            __XlatePyVal::Tuple(vec![
                                __xlate_py_from_json((&__pyt_125.0)),
                                __XlatePyVal::Int((*(&__pyt_125.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __a = __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.applied.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("metricRecorded").to_string()),
            );
            let __b = __XlatePyVal::Bool((true));
            if !(matches!(__a, __XlatePyVal::Bool(true))) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
                    None,
                );
            }
        };
    }
    pub async fn test_applied_ledger_with_metric_recorded_skips_metric(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_128| {
                        let __pyt_129 = (__pyv_128);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_129.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_129.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.worker._metric_buffer)
                        .iter()
                        .map(|__pyv_134| {
                            let __pyt_135 = (__pyv_134);
                            __XlatePyVal::Tuple(vec![
                                __xlate_py_from_json((&__pyt_135.0)),
                                __XlatePyVal::Int((*(&__pyt_135.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_applying_only_becomes_apply_uncertain(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applying")).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_138| {
                        let __pyt_139 = (__pyv_138);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_139.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_139.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("apply_uncertain").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_failed_ledger_rewrites_failed_without_reapplying(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.applied.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("failed")).unwrap(),
                    ),
                    (
                        ("error").to_string(),
                        serde_json::to_value(&("insufficient_funds")).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_142| {
                        let __pyt_143 = (__pyv_142);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_143.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_143.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_normal_flow_writes_applied_ledger(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut entry = (self.applied.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(entry)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("applied").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(entry)),
                __XlatePyVal::Str(("appliedAmount").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __a = __xlate_py_subscript(
                __xlate_py_from_json(&(entry)),
                __XlatePyVal::Str(("metricRecorded").to_string()),
            );
            let __b = __XlatePyVal::Bool((true));
            if !(matches!(__a, __XlatePyVal::Bool(true))) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.wallet.change_calls)
                        .iter()
                        .map(|__pyv_148| {
                            let __pyt_149 = (__pyv_148);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_149.0).to_string()),
                                __XlatePyVal::Int((*(&__pyt_149.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_failed_op_writes_failed_ledger(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 100);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut entry = (self.applied.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(entry)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(entry)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.wallet.change_calls)
                        .iter()
                        .map(|__pyv_154| {
                            let __pyt_155 = (__pyv_154);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_155.0).to_string()),
                                __XlatePyVal::Int((*(&__pyt_155.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone()["status"] = serde_json::to_value(&("pending")).unwrap();
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut record = (self.kv.store)
            .get(
                ((op)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (op).get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()
                    ),
                )
            })
            .clone();
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("failed").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(&(record)),
                __XlatePyVal::Str(("error").to_string()),
            ),
            __XlatePyVal::Str(("insufficient_funds").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_builtin(
                "len",
                vec![__XlatePyVal::List(
                    (self.wallet.change_calls)
                        .iter()
                        .map(|__pyv_160| {
                            let __pyt_161 = (__pyv_160);
                            __XlatePyVal::Tuple(vec![
                                __XlatePyVal::Str((&__pyt_161.0).to_string()),
                                __XlatePyVal::Int((*(&__pyt_161.1)) as i128),
                            ])
                        })
                        .collect(),
                )],
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            Some(format!("{}", "再処理で財布に触ってはいけない")),
        );
    }
    pub async fn test_applying_write_failure_blocks_apply(&mut self) {
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        self.applied.fail_set_call_numbers = std::collections::HashSet::from([1]);
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.wallet.change_calls)
                    .iter()
                    .map(|__pyv_164| {
                        let __pyt_165 = (__pyv_164);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_165.0).to_string()),
                            __XlatePyVal::Int((*(&__pyt_165.1)) as i128),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("pending").to_string()),
            self.__base.long_message,
            None,
        );
        self.applied.fail_set_call_numbers = {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| (__x).as_i64().unwrap())
                .collect::<HashSet<i64>>()
        };
        self._age_claim(__str_of(
            &((op)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_terminal_ops_prune_their_ledger(&mut self) {
        let mut op_id = "op-done-ledger";
        self.kv.store[op_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(op_id)).unwrap()),
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("done")).unwrap(),
                    ),
                    (
                        ("appliedAt").to_string(),
                        serde_json::to_value(&(100)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.applied.store[op_id] = serde_json::to_value(
            &(serde_json::Value::Object(
                vec![
                    (
                        ("status").to_string(),
                        serde_json::to_value(&("applied")).unwrap(),
                    ),
                    (
                        ("appliedAmount").to_string(),
                        serde_json::to_value(&(300)).unwrap(),
                    ),
                    (
                        ("metricRecorded").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (("at").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        )
        .unwrap();
        self.worker._last_full_scan_ms = 0;
        __xlate_assert_eq(
            __XlatePyVal::Int(((self.worker.poll_once()).await) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str((op_id).to_string()),
            __xlate_py_from_json(&(self.applied.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str((op_id).to_string()),
            __xlate_py_from_json(&(self.kv.store)),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_worker_without_applied_kv_keeps_old_behavior(&mut self) {
        let mut worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || self.wallet,
                &(serde_json::to_value(&(self.store)).unwrap()),
                self._record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                (),
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                {
                    let _ = (());
                    &serde_json::Value::Null
                },
            );
        self.wallet.balances.insert(ME.to_string(), 1000);
        let mut op = self.add_op(HashMap::from([(
            "amount".to_string(),
            serde_json::to_value(&(300)).unwrap(),
        )]));
        __xlate_assert_eq(
            __XlatePyVal::Int(((worker.poll_once()).await) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((700) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(&(self.applied.store)),
            __XlatePyVal::Dict(vec![]),
            self.__base.long_message,
            None,
        );
    }
}

pub struct TestParseApplied {
    pub __base: __XlateTestCase,
}
impl TestParseApplied {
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
                        "test_none_is_absent" => __xlate_catch(|| {
                            self.test_none_is_absent();
                        }),
                        "test_applied_entry_is_normalized" => __xlate_catch(|| {
                            self.test_applied_entry_is_normalized();
                        }),
                        "test_broken_entry_is_applying" => __xlate_catch(|| {
                            self.test_broken_entry_is_applying();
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
    pub fn test_none_is_absent(&mut self) {
        {
            let __v = match &(crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::_parse_applied({ let _ = (()); &serde_json::Value::Null })) { Some(__pyv_167) => __xlate_py_from_json((__pyv_167)), None => __XlatePyVal::Null };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
    }
    pub fn test_applied_entry_is_normalized(&mut self) {
        let mut entry = crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::_parse_applied(&(serde_json::Value::Object(vec![(("status").to_string(), serde_json::to_value(&("applied")).unwrap()), (("appliedAmount").to_string(), serde_json::to_value(&(300)).unwrap()), (("metricRecorded").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())));
        __xlate_assert_eq(
            match &(entry) {
                Some(__pyv_169) => __xlate_py_from_json((__pyv_169)),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Dict(vec![
                (
                    __XlatePyVal::Str(("status").to_string()),
                    __XlatePyVal::Str(("applied").to_string()),
                ),
                (
                    __XlatePyVal::Str(("appliedAmount").to_string()),
                    __XlatePyVal::Int((300) as i128),
                ),
                (
                    __XlatePyVal::Str(("metricRecorded").to_string()),
                    __XlatePyVal::Bool((true)),
                ),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_broken_entry_is_applying(&mut self) {
        let mut parse = wb.WorldBoxEconomyWorker._parse_applied;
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

pub struct TestNextPollDelay {
    pub __base: __XlateTestCase,
}
impl TestNextPollDelay {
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
                        "test_full_batch_repolls_immediately" => __xlate_catch(|| {
                            self.test_full_batch_repolls_immediately();
                        }),
                        "test_busy_when_anything_handled" => __xlate_catch(|| {
                            self.test_busy_when_anything_handled();
                        }),
                        "test_idle_backs_off_exponentially_to_cap" => __xlate_catch(|| {
                            self.test_idle_backs_off_exponentially_to_cap();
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
    pub fn test_full_batch_repolls_immediately(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    crate::core::general::circulation::worldbox_economy::MAX_BATCH,
                    5.0,
                )),
            ),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    crate::core::general::circulation::worldbox_economy::MAX_BATCH + 1,
                    0.4,
                )),
            ),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_busy_when_anything_handled(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(1, 5.0)),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(3, 0.1)),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_idle_backs_off_exponentially_to_cap(&mut self) {
        let mut delay = crate::core::general::circulation::worldbox_economy::POLL_BUSY_SECONDS;
        let mut seen = vec![];
        for _ in 0..6 {
            delay = crate::core::general::circulation::worldbox_economy::next_poll_delay(0, delay);
            seen.push(delay);
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_true(
            __xlate_py_builtin(
                "all",
                vec![__XlatePyVal::List(
                    ((seen
                        .iter()
                        .zip(__xlate_slice_vec(&seen, Some(1 as i64), None, None).iter())
                        .map(|(__a, __b)| (__a.clone(), __b.clone()))
                        .collect::<Vec<_>>()
                        .iter()
                        .cloned()
                        .filter_map(|__comp_item| {
                            let (a, b) = __comp_item.clone();
                            Some(b >= a)
                        }))
                    .collect::<Vec<_>>())
                    .iter()
                    .map(|__pyv_173| __XlatePyVal::Bool(*(__pyv_173)))
                    .collect(),
                )],
            ),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::next_poll_delay(
                    0,
                    crate::core::general::circulation::worldbox_economy::POLL_SECONDS,
                )),
            ),
            __XlatePyVal::Float(
                (crate::core::general::circulation::worldbox_economy::POLL_SECONDS),
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub struct TestAdaptiveEconomyLoop {
    pub __base: __XlateTestCase,
}
impl TestAdaptiveEconomyLoop {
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
                        "test_loop_survives_poll_exceptions_and_cancels" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_loop_survives_poll_exceptions_and_cancels()).await;
                            });
                        }),
                        "test_loop_waits_for_before_callback" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_loop_waits_for_before_callback()).await;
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
                        "test_loop_survives_poll_exceptions_and_cancels" => {
                            __xlate_catch_future(async {
                                (self.test_loop_survives_poll_exceptions_and_cancels()).await;
                            })
                            .await
                        }
                        "test_loop_waits_for_before_callback" => {
                            __xlate_catch_future(async {
                                (self.test_loop_waits_for_before_callback()).await;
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
    pub async fn test_loop_survives_poll_exceptions_and_cancels(&mut self) {
        // import asyncio (mapped)
        let mut calls = serde_json::Value::Object(
            vec![(("n").to_string(), serde_json::to_value(&(0)).unwrap())]
                .into_iter()
                .collect(),
        );
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct FlakyWorker {}
        impl FlakyWorker {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn poll_once(&self) -> i64 {
                (calls)
                    .get("n")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                    .clone() += 1;
                if __xlate_value_compare(
                    "==",
                    &(calls)
                        .get("n")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                        .clone(),
                    &serde_json::to_value(&(1)).unwrap(),
                ) {
                    __xlate_raise("RuntimeError", format!("{}", "boom"));
                }
                0
            }
        }
        let mut r#loop =
            crate::core::general::circulation::worldbox_economy::AdaptiveEconomyLoop::new(
                FlakyWorker(),
                (),
            );
        __xlate_assert_false(
            __XlatePyVal::Bool((r#loop.is_running())),
            self.__base.long_message,
            None,
        );
        r#loop.start();
        r#loop.start();
        __xlate_assert_true(
            __XlatePyVal::Bool((r#loop.is_running())),
            self.__base.long_message,
            None,
        );
        for _ in 0..100 {
            if __xlate_value_compare(
                ">=",
                &(calls)
                    .get("n")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "n")))
                    .clone(),
                &serde_json::to_value(&(3)).unwrap(),
            ) {
                break;
            }
            (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        }
        __xlate_assert_cmp(
            __xlate_py_subscript(
                __xlate_py_from_json(&(calls)),
                __XlatePyVal::Str(("n").to_string()),
            ),
            __XlatePyVal::Int((3) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((r#loop.is_running())),
            self.__base.long_message,
            None,
        );
        r#loop.cancel();
        __xlate_assert_false(
            __XlatePyVal::Bool((r#loop.is_running())),
            self.__base.long_message,
            None,
        );
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
    pub async fn test_loop_waits_for_before_callback(&mut self) {
        // import asyncio (mapped)
        let mut ready = todo!("UNIMPLEMENTED: `asyncio.Event()` requires an async runtime (tokio/async-std) and is unsupported");
        let mut polled = todo!("UNIMPLEMENTED: `asyncio.Event()` requires an async runtime (tokio/async-std) and is unsupported");
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct Worker {}
        impl Worker {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub async fn poll_once(&self) -> i64 {
                polled.set();
                0
            }
        }
        async fn before() {
            (ready.wait()).await;
        }
        let mut r#loop =
            crate::core::general::circulation::worldbox_economy::AdaptiveEconomyLoop::new(
                Worker(),
                before,
            );
        r#loop.start();
        (todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        ready.set();
        (todo!("UNIMPLEMENTED: `asyncio.wait_for()` requires an async runtime (tokio/async-std) and is unsupported")).await;
        r#loop.cancel();
    }
}

pub fn test_apply_metric_aggregates_by_reason() {
    use crate::core::general::circulation::worldbox_economy::apply_metric;
    let mut rec = apply_metric(
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("shop_sale")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        120,
        Some(5000),
    );
    if !(__xlate_value_compare(
        "==",
        &rec,
        &serde_json::Value::Object(
            vec![
                (
                    ("earn").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("shop_sale").to_string(),
                            serde_json::to_value(&(120)).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("spend").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("bankroll").to_string(),
                    serde_json::to_value(&(5000)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("earn")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("shop_sale")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        30,
        Some(4800),
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("arena_entry")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        50,
        Some(4800),
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("gamble")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("casino_slot")).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(200)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        450,
        { None },
    );
    rec = apply_metric(
        &(rec),
        &(serde_json::Value::Object(
            vec![
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("transfer")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("gift")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        999,
        { None },
    );
    if !(__xlate_value_compare(
        "==",
        &((rec)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone())
        .get("shop_sale")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "shop_sale")))
        .clone(),
        &serde_json::to_value(&(150)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((rec)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone())
        .get("arena_entry")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "arena_entry")))
        .clone(),
        &serde_json::to_value(&(50)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((rec)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone())
        .get("casino_bet")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "casino_bet")))
        .clone(),
        &serde_json::to_value(&(200)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((rec)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone())
        .get("casino_payout")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "casino_payout")))
        .clone(),
        &serde_json::to_value(&(450)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "not-in",
        &serde_json::to_value(&("gift")).unwrap(),
        &(rec)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone(),
    ) && __xlate_value_compare(
        "not-in",
        &serde_json::to_value(&("gift")).unwrap(),
        &(rec)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &(rec)
            .get("bankroll")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bankroll")))
            .clone(),
        &serde_json::to_value(&(4800)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_wbstate_lines_format() {
    use crate::core::support::worldbox::state::build_state_lines;
    let mut lines = build_state_lines(
        "123".to_string(),
        Some(1500),
        Some(serde_json::Value::Object(
            vec![
                (("hp").to_string(), serde_json::to_value(&(80)).unwrap()),
                (("hunger").to_string(), serde_json::to_value(&(55)).unwrap()),
                (
                    ("role").to_string(),
                    serde_json::to_value(&("blade")).unwrap(),
                ),
                (
                    ("mastery").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("blade").to_string(),
                            (serde_json::Value::Object(
                                vec![(("xp").to_string(), serde_json::to_value(&(90)).unwrap())]
                                    .into_iter()
                                    .collect(),
                            ))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("items").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("wood").to_string(), serde_json::to_value(&(5)).unwrap()),
                            (
                                ("iron_sword").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                            (("stone").to_string(), serde_json::to_value(&(3)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        Some(serde_json::Value::Object(
            vec![
                (
                    ("space").to_string(),
                    serde_json::to_value(&("world")).unwrap(),
                ),
                (("x").to_string(), serde_json::to_value(&(10.5)).unwrap()),
                (("y").to_string(), serde_json::to_value(&(-3.2)).unwrap()),
            ]
            .into_iter()
            .collect(),
        )),
        { None },
        Some("テスト国".to_string()),
        Some("king".to_string()),
    );
    let mut text = lines.join("\n");
    if !(text.contains("1,500")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("HP 80") && text.contains("剣士") && text.contains("ランク 3")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("計 9 個")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("world")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.contains("テスト国")) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut empty = build_state_lines(
        "999".to_string(),
        { None },
        { None },
        { None },
        { None },
        { None },
        { None },
    );
    if !(empty.join("\n").contains("未プレイ")) {
        __xlate_raise("AssertionError", String::new());
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MatchingKV {
    pub __base: FakeKV,
    pub matching_calls: i64,
    pub load_all_calls: i64,
}
impl MatchingKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: FakeKV::__xlate_placeholder(),
            matching_calls: 0i64,
            load_all_calls: 0i64,
        }
    }
    pub fn new() -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.__base = FakeKV::new();
        __this.matching_calls = 0;
        __this.load_all_calls = 0;
        __this.__base.deleted = Vec::<String>::new();
        __this
    }
    // UNIMPLEMENTED: return type of `load_all` cannot be determined uniquely from its return statements (tests/test_worldbox_economy.py:1046:4)
    // UNIMPLEMENTED: function `load_matching` has unannotated parameter(s): match (tests/test_worldbox_economy.py:1050:4)
    // UNIMPLEMENTED: function `delete` has unannotated parameter(s): key (tests/test_worldbox_economy.py:1057:4)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct CountingMetricsKV {
    pub __base: FakeKV,
}
impl CountingMetricsKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: FakeKV::__xlate_placeholder(),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.__base = FakeKV::new();
        __this.__base.set_calls = 0;
        __this
    }
    // UNIMPLEMENTED: function `set` has unannotated parameter(s): key, value (tests/test_worldbox_economy.py:1067:4)
}

pub struct TestPendingFastPath {
    pub __base: __XlateTestCase,
    pub kv: MatchingKV,
    pub wallet: FakeWallet,
    pub store: FakeEconomyStore,
    pub history: Vec<Value>,
    pub metrics: CountingMetricsKV,
    pub worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker,
    pub _seq: i64,
}
impl TestPendingFastPath {
    pub fn __xlate_placeholder() -> Self {
        Self { __base: __XlateTestCase::new(), kv: MatchingKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), metrics: CountingMetricsKV::__xlate_placeholder(), worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 }
    }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), kv: MatchingKV::__xlate_placeholder(), wallet: FakeWallet::__xlate_placeholder(), store: FakeEconomyStore::__xlate_placeholder(), history: Vec::new(), metrics: CountingMetricsKV::__xlate_placeholder(), worker: crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::__xlate_placeholder(), _seq: 0i64 };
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_poll_uses_matching_not_full_scan" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_poll_uses_matching_not_full_scan()).await;
                            });
                        }),
                        "test_full_scan_prunes_terminal_ops" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_full_scan_prunes_terminal_ops()).await;
                            });
                        }),
                        "test_metrics_are_batched_until_flush" => __xlate_catch(|| {
                            __xlate_block_on(async {
                                (self.test_metrics_are_batched_until_flush()).await;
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
                        "add_op" => __xlate_catch(|| {
                            self.add_op(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_poll_uses_matching_not_full_scan" => {
                            __xlate_catch_future(async {
                                (self.test_poll_uses_matching_not_full_scan()).await;
                            })
                            .await
                        }
                        "test_full_scan_prunes_terminal_ops" => {
                            __xlate_catch_future(async {
                                (self.test_full_scan_prunes_terminal_ops()).await;
                            })
                            .await
                        }
                        "test_metrics_are_batched_until_flush" => {
                            __xlate_catch_future(async {
                                (self.test_metrics_are_batched_until_flush()).await;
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
        self.kv = MatchingKV::new();
        self.wallet = FakeWallet::new();
        self.wallet.balances.insert(ME.to_string(), 100000);
        self.store = FakeEconomyStore::new(100000, 0);
        self.history = Vec::<serde_json::Value>::new();
        self.metrics = CountingMetricsKV::new();
        // UNIMPLEMENTED: function `record` has unannotated parameter(s): sender, receiver, amount, reason (tests/test_worldbox_economy.py:1083:8)
        self.worker =
            crate::core::general::circulation::worldbox_economy::WorldBoxEconomyWorker::new(
                &(serde_json::to_value(&(self.kv)).unwrap()),
                || self.wallet,
                &(serde_json::to_value(&(self.store)).unwrap()),
                record,
                &(serde_json::to_value(&(FakeWallet::__classvar_INSUFFICIENT())).unwrap()),
                &(serde_json::to_value(&(NEW_USER_BALANCE)).unwrap()),
                (),
                &(serde_json::to_value(&(self.metrics)).unwrap()),
                {
                    let _ = (());
                    &serde_json::Value::Null
                },
            );
        self._seq = 0;
    }
    pub fn add_op(&mut self, overrides: HashMap<String, Value>) -> Value {
        self._seq += 1;
        let mut op = serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(
                        &(format!("op-{}-fast", __xlate_pyformat_i64(self._seq, "04d"))),
                    )
                    .unwrap(),
                ),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&("spend")).unwrap(),
                ),
                (
                    ("userKey").to_string(),
                    serde_json::to_value(&(format!("discord:{}", ME))).unwrap(),
                ),
                (
                    ("discordId").to_string(),
                    serde_json::to_value(&(ME)).unwrap(),
                ),
                (
                    ("amount").to_string(),
                    serde_json::to_value(&(100)).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&("build_house")).unwrap(),
                ),
                (
                    ("status").to_string(),
                    serde_json::to_value(&("pending")).unwrap(),
                ),
                (
                    ("createdAt").to_string(),
                    serde_json::to_value(&(1700000000000 + self._seq)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        {
            let __src = serde_json::to_value(&(overrides)).unwrap();
            if let Some(__o) = __src.as_object() {
                for (__k, __v) in __o {
                    (op).as_object_mut()
                        .unwrap()
                        .insert(__k.clone(), __v.clone());
                }
            }
        };
        self.kv.__base.store[(op)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()] = serde_json::to_value(&(op)).unwrap();
        op
    }
    pub async fn test_poll_uses_matching_not_full_scan(&mut self) {
        let mut op = self.add_op(HashMap::new());
        for i in 0..50 {
            self.kv.__base.store[format!("old-{}", i)] = serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![
                        (
                            ("id").to_string(),
                            serde_json::to_value(&(format!("old-{}", i))).unwrap(),
                        ),
                        (
                            ("status").to_string(),
                            serde_json::to_value(&("done")).unwrap(),
                        ),
                        (
                            ("appliedAt").to_string(),
                            serde_json::to_value(&(i)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap();
        }
        self.worker._last_full_scan_ms =
            crate::core::general::circulation::worldbox_economy::_now_ms();
        let mut handled = (self.worker.poll_once()).await;
        __xlate_assert_eq(
            __XlatePyVal::Int((handled) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.kv.matching_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.kv.load_all_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(self.kv.__base.store)),
                    __xlate_py_subscript(
                        __xlate_py_from_json(&(op)),
                        __XlatePyVal::Str(("id").to_string()),
                    ),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (self
                    .wallet
                    .balances
                    .get(ME)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", ME)))
                    .clone()) as i128,
            ),
            __xlate_py_binop(
                "-",
                __XlatePyVal::Int((100000) as i128),
                __XlatePyVal::Int((100) as i128),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_full_scan_prunes_terminal_ops(&mut self) {
        let mut keep = crate::core::general::circulation::worldbox_economy::PRUNE_KEEP_TERMINAL;
        wb.PRUNE_KEEP_TERMINAL = 2;
        // UNIMPLEMENTED: `await` inside `try`/`except` with a cancellation-catching handler, a `finally`, or outside an async function is unsupported (Rust cancellation drops the future instead of raising CancelledError) (tests/test_worldbox_economy.py:1131:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __xlate_py_sorted_of(__XlatePyVal::List(
                (self.kv.__base.deleted)
                    .iter()
                    .map(|__pyv_176| __XlatePyVal::Str((__pyv_176).to_string()))
                    .collect(),
            )),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("term-0").to_string()),
                __XlatePyVal::Str(("term-1").to_string()),
                __XlatePyVal::Str(("term-2").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("term-3").to_string()),
            __xlate_py_from_json(&(self.kv.__base.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("term-4").to_string()),
            __xlate_py_from_json(&(self.kv.__base.store)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_from_json(
                    &((self.kv.__base.store)
                        .get((op["id"]) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()),
                ),
                __XlatePyVal::Str(("status").to_string()),
            ),
            __XlatePyVal::Str(("done").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub async fn test_metrics_are_batched_until_flush(&mut self) {
        for _ in 0..3 {
            self.add_op(HashMap::new());
        }
        self.worker._last_full_scan_ms =
            crate::core::general::circulation::worldbox_economy::_now_ms();
        let mut handled = (self.worker.poll_once()).await;
        __xlate_assert_eq(
            __XlatePyVal::Int((handled) as i128),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((self.metrics.__base.set_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        (self.worker._flush_metrics(true)).await;
        __xlate_assert_eq(
            __XlatePyVal::Int((self.metrics.__base.set_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let (mut record) = {
            let __seq = &(self
                .metrics
                .__base
                .store
                .as_object()
                .unwrap()
                .values()
                .cloned()
                .collect::<Vec<serde_json::Value>>()
                .iter()
                .cloned()
                .collect::<Vec<_>>());
            (__seq[0].clone())
        };
        __xlate_assert_eq(
            __xlate_py_subscript(
                __xlate_py_subscript(
                    __xlate_py_from_json(&(record)),
                    __XlatePyVal::Str(("spend").to_string()),
                ),
                __XlatePyVal::Str(("build_house").to_string()),
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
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
                    "tests.test_worldbox_economy",
                    &[
                        ("WorkerCase", &[]),
                        (
                            "TestParseOp",
                            &[
                                "test_accepts_dict_and_json_string",
                                "test_rejects_broken_values",
                            ],
                        ),
                        (
                            "TestSpend",
                            &[
                                "test_idempotent_rerun",
                                "test_spend_insufficient_funds",
                                "test_spend_success",
                            ],
                        ),
                        (
                            "TestEarn",
                            &[
                                "test_earn_arena_pvp_fee_refund_reason",
                                "test_earn_arena_pvp_prize_reason",
                                "test_earn_arena_tournament_prize_reason",
                                "test_earn_arena_tournament_refund_reason",
                                "test_earn_capped_by_bankroll",
                                "test_earn_casino_tournament_prize_reason",
                                "test_earn_casino_tournament_refund_reason",
                                "test_earn_credit_failure_refunds_house",
                                "test_earn_full_payout",
                                "test_earn_reason_whitelist",
                                "test_earn_shop_sale_reason",
                                "test_earn_token_sell_reason",
                                "test_earn_work_reason_rejected",
                                "test_earn_zero_bankroll_records_zero",
                            ],
                        ),
                        (
                            "TestTransfer",
                            &[
                                "test_transfer_insufficient_in_fallback",
                                "test_transfer_rpc_error_fails_without_moving",
                                "test_transfer_rpc_unavailable_falls_back",
                                "test_transfer_via_rpc",
                            ],
                        ),
                        (
                            "TestSteal",
                            &[
                                "test_steal_actor_created_with_starting_balance",
                                "test_steal_capped_by_victim_balance",
                                "test_steal_moves_from_victim_to_actor",
                                "test_steal_zero_balance_records_zero",
                            ],
                        ),
                        (
                            "TestGamble",
                            &[
                                "test_gamble_credit_failure_refunds_bet_and_house",
                                "test_gamble_insufficient_funds_pays_nothing",
                                "test_gamble_loss_recycles_bet",
                                "test_gamble_missing_payout_is_invalid_op",
                                "test_gamble_reason_whitelist",
                                "test_gamble_win_capped_by_bankroll",
                                "test_gamble_win_pays_profit_from_bankroll",
                            ],
                        ),
                        (
                            "TestGamblePrepaid",
                            &[
                                "test_prepaid_credit_failure_does_not_refund_bet",
                                "test_prepaid_loss_recycles_without_debit",
                                "test_prepaid_new_reasons_accepted",
                                "test_prepaid_partial_return_recycles_difference",
                                "test_prepaid_win_pays_stake_and_profit",
                            ],
                        ),
                        (
                            "TestQueueBehavior",
                            &[
                                "test_batch_is_bounded",
                                "test_fresh_claim_blocks_and_stale_claim_reclaims",
                                "test_invalid_ops_are_tombstoned_and_queue_drains",
                                "test_kv_failure_returns_zero_and_recovers",
                                "test_non_pending_records_are_untouched",
                                "test_wallet_missing_leaves_ops_pending",
                                "test_wallet_provider_raising_is_absorbed",
                            ],
                        ),
                        (
                            "TestAppliedLedger",
                            &[
                                "test_applied_ledger_restores_done_without_reapplying",
                                "test_applied_ledger_with_metric_recorded_skips_metric",
                                "test_applying_only_becomes_apply_uncertain",
                                "test_applying_write_failure_blocks_apply",
                                "test_failed_ledger_rewrites_failed_without_reapplying",
                                "test_failed_op_writes_failed_ledger",
                                "test_normal_flow_writes_applied_ledger",
                                "test_result_write_failure_does_not_double_apply",
                                "test_terminal_ops_prune_their_ledger",
                                "test_worker_without_applied_kv_keeps_old_behavior",
                            ],
                        ),
                        (
                            "TestParseApplied",
                            &[
                                "test_applied_entry_is_normalized",
                                "test_broken_entry_is_applying",
                                "test_none_is_absent",
                            ],
                        ),
                        (
                            "TestNextPollDelay",
                            &[
                                "test_busy_when_anything_handled",
                                "test_full_batch_repolls_immediately",
                                "test_idle_backs_off_exponentially_to_cap",
                            ],
                        ),
                        (
                            "TestAdaptiveEconomyLoop",
                            &[
                                "test_loop_survives_poll_exceptions_and_cancels",
                                "test_loop_waits_for_before_callback",
                            ],
                        ),
                        (
                            "TestPendingFastPath",
                            &[
                                "test_full_scan_prunes_terminal_ops",
                                "test_metrics_are_batched_until_flush",
                                "test_poll_uses_matching_not_full_scan",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_worldbox_economy");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAdaptiveEconomyLoop",
                "test_loop_survives_poll_exceptions_and_cancels",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAdaptiveEconomyLoop",
                "test_loop_waits_for_before_callback",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAdaptiveEconomyLoop",
                        "test_loop_survives_poll_exceptions_and_cancels",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAdaptiveEconomyLoop::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels".to_string();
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
                                __ut_case.test_loop_survives_poll_exceptions_and_cancels(),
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
                        __ut_result.finish_test("test_loop_survives_poll_exceptions_and_cancels (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_survives_poll_exceptions_and_cancels", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAdaptiveEconomyLoop",
                        "test_loop_waits_for_before_callback",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAdaptiveEconomyLoop::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback".to_string();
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
                                __ut_case.test_loop_waits_for_before_callback(),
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
                        __ut_result.finish_test("test_loop_waits_for_before_callback (tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback)", "tests.test_worldbox_economy.TestAdaptiveEconomyLoop.test_loop_waits_for_before_callback", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applied_ledger_restores_done_without_reapplying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applied_ledger_with_metric_recorded_skips_metric",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applying_only_becomes_apply_uncertain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_applying_write_failure_blocks_apply",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_failed_ledger_rewrites_failed_without_reapplying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_failed_op_writes_failed_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_normal_flow_writes_applied_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_result_write_failure_does_not_double_apply",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_terminal_ops_prune_their_ledger",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestAppliedLedger",
                "test_worker_without_applied_kv_keeps_old_behavior",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applied_ledger_restores_done_without_reapplying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying".to_string();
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
                                __ut_case.test_applied_ledger_restores_done_without_reapplying(),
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
                        __ut_result.finish_test("test_applied_ledger_restores_done_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_restores_done_without_reapplying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applied_ledger_with_metric_recorded_skips_metric",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric".to_string();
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
                                __ut_case.test_applied_ledger_with_metric_recorded_skips_metric(),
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
                        __ut_result.finish_test("test_applied_ledger_with_metric_recorded_skips_metric (tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric)", "tests.test_worldbox_economy.TestAppliedLedger.test_applied_ledger_with_metric_recorded_skips_metric", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applying_only_becomes_apply_uncertain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain".to_string();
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
                                __ut_case.test_applying_only_becomes_apply_uncertain(),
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
                        __ut_result.finish_test("test_applying_only_becomes_apply_uncertain (tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_only_becomes_apply_uncertain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_applying_write_failure_blocks_apply",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply".to_string();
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
                                __ut_case.test_applying_write_failure_blocks_apply(),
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
                        __ut_result.finish_test("test_applying_write_failure_blocks_apply (tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_applying_write_failure_blocks_apply", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_failed_ledger_rewrites_failed_without_reapplying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying".to_string();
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
                                __ut_case.test_failed_ledger_rewrites_failed_without_reapplying(),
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
                        __ut_result.finish_test("test_failed_ledger_rewrites_failed_without_reapplying (tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_ledger_rewrites_failed_without_reapplying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_failed_op_writes_failed_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger".to_string();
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
                                __ut_case.test_failed_op_writes_failed_ledger(),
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
                        __ut_result.finish_test("test_failed_op_writes_failed_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_failed_op_writes_failed_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_normal_flow_writes_applied_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger".to_string();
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
                                __ut_case.test_normal_flow_writes_applied_ledger(),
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
                        __ut_result.finish_test("test_normal_flow_writes_applied_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_normal_flow_writes_applied_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_result_write_failure_does_not_double_apply",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply".to_string();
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
                                __ut_case.test_result_write_failure_does_not_double_apply(),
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
                        __ut_result.finish_test("test_result_write_failure_does_not_double_apply (tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply)", "tests.test_worldbox_economy.TestAppliedLedger.test_result_write_failure_does_not_double_apply", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_terminal_ops_prune_their_ledger",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger".to_string();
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
                                __ut_case.test_terminal_ops_prune_their_ledger(),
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
                        __ut_result.finish_test("test_terminal_ops_prune_their_ledger (tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger)", "tests.test_worldbox_economy.TestAppliedLedger.test_terminal_ops_prune_their_ledger", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestAppliedLedger",
                        "test_worker_without_applied_kv_keeps_old_behavior",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)", "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestAppliedLedger::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior".to_string();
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
                                __ut_case.test_worker_without_applied_kv_keeps_old_behavior(),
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
                        __ut_result.finish_test("test_worker_without_applied_kv_keeps_old_behavior (tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior)", "tests.test_worldbox_economy.TestAppliedLedger.test_worker_without_applied_kv_keeps_old_behavior", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_arena_pvp_fee_refund_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_arena_pvp_prize_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_arena_tournament_prize_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_arena_tournament_refund_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_capped_by_bankroll",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_casino_tournament_prize_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_casino_tournament_refund_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_credit_failure_refunds_house",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_full_payout",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_reason_whitelist",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_shop_sale_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_token_sell_reason",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_work_reason_rejected",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestEarn",
                "test_earn_zero_bankroll_records_zero",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_arena_pvp_fee_refund_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_arena_pvp_fee_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_arena_pvp_fee_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason".to_string();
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
                                __ut_case.test_earn_arena_pvp_fee_refund_reason(),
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
                        __ut_result.finish_test("test_earn_arena_pvp_fee_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_fee_refund_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_arena_pvp_prize_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_arena_pvp_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_arena_pvp_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason"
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
                                __ut_case.test_earn_arena_pvp_prize_reason(),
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
                        __ut_result.finish_test("test_earn_arena_pvp_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_pvp_prize_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_arena_tournament_prize_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_arena_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_arena_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason".to_string();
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
                                __ut_case.test_earn_arena_tournament_prize_reason(),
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
                        __ut_result.finish_test("test_earn_arena_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_prize_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_arena_tournament_refund_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_arena_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_arena_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason".to_string();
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
                                __ut_case.test_earn_arena_tournament_refund_reason(),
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
                        __ut_result.finish_test("test_earn_arena_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_arena_tournament_refund_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_capped_by_bankroll",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_capped_by_bankroll (tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_capped_by_bankroll (tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll)", "tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll"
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
                                __ut_case.test_earn_capped_by_bankroll(),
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
                        __ut_result.finish_test("test_earn_capped_by_bankroll (tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll)", "tests.test_worldbox_economy.TestEarn.test_earn_capped_by_bankroll", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_casino_tournament_prize_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_casino_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_casino_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason".to_string();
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
                                __ut_case.test_earn_casino_tournament_prize_reason(),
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
                        __ut_result.finish_test("test_earn_casino_tournament_prize_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_prize_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_casino_tournament_refund_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_casino_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_casino_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason".to_string();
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
                                __ut_case.test_earn_casino_tournament_refund_reason(),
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
                        __ut_result.finish_test("test_earn_casino_tournament_refund_reason (tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_casino_tournament_refund_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_credit_failure_refunds_house",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_credit_failure_refunds_house (tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_credit_failure_refunds_house (tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house)", "tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house".to_string();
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
                                __ut_case.test_earn_credit_failure_refunds_house(),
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
                        __ut_result.finish_test("test_earn_credit_failure_refunds_house (tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house)", "tests.test_worldbox_economy.TestEarn.test_earn_credit_failure_refunds_house", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_full_payout",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_full_payout (tests.test_worldbox_economy.TestEarn.test_earn_full_payout)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_full_payout (tests.test_worldbox_economy.TestEarn.test_earn_full_payout)", "tests.test_worldbox_economy.TestEarn.test_earn_full_payout", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_full_payout"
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
                                __ut_case.test_earn_full_payout(),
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
                        __ut_result.finish_test("test_earn_full_payout (tests.test_worldbox_economy.TestEarn.test_earn_full_payout)", "tests.test_worldbox_economy.TestEarn.test_earn_full_payout", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_reason_whitelist",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_reason_whitelist (tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_reason_whitelist (tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist)", "tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist"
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
                                __ut_case.test_earn_reason_whitelist(),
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
                        __ut_result.finish_test("test_earn_reason_whitelist (tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist)", "tests.test_worldbox_economy.TestEarn.test_earn_reason_whitelist", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_shop_sale_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_shop_sale_reason (tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_shop_sale_reason (tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason"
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
                                __ut_case.test_earn_shop_sale_reason(),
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
                        __ut_result.finish_test("test_earn_shop_sale_reason (tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_shop_sale_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_token_sell_reason",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_token_sell_reason (tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_token_sell_reason (tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason"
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
                                __ut_case.test_earn_token_sell_reason(),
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
                        __ut_result.finish_test("test_earn_token_sell_reason (tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason)", "tests.test_worldbox_economy.TestEarn.test_earn_token_sell_reason", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_work_reason_rejected",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_work_reason_rejected (tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_work_reason_rejected (tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected)", "tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected"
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
                                __ut_case.test_earn_work_reason_rejected(),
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
                        __ut_result.finish_test("test_earn_work_reason_rejected (tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected)", "tests.test_worldbox_economy.TestEarn.test_earn_work_reason_rejected", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestEarn",
                        "test_earn_zero_bankroll_records_zero",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_earn_zero_bankroll_records_zero (tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_earn_zero_bankroll_records_zero (tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero)", "tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestEarn::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero".to_string();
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
                                __ut_case.test_earn_zero_bankroll_records_zero(),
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
                        __ut_result.finish_test("test_earn_zero_bankroll_records_zero (tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero)", "tests.test_worldbox_economy.TestEarn.test_earn_zero_bankroll_records_zero", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_credit_failure_refunds_bet_and_house",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_insufficient_funds_pays_nothing",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_loss_recycles_bet",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_missing_payout_is_invalid_op",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_reason_whitelist",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_win_capped_by_bankroll",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamble",
                "test_gamble_win_pays_profit_from_bankroll",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_credit_failure_refunds_bet_and_house",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_credit_failure_refunds_bet_and_house (tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_credit_failure_refunds_bet_and_house (tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house)", "tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house".to_string();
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
                                __ut_case.test_gamble_credit_failure_refunds_bet_and_house(),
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
                        __ut_result.finish_test("test_gamble_credit_failure_refunds_bet_and_house (tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house)", "tests.test_worldbox_economy.TestGamble.test_gamble_credit_failure_refunds_bet_and_house", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_insufficient_funds_pays_nothing",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_insufficient_funds_pays_nothing (tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_insufficient_funds_pays_nothing (tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing)", "tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing".to_string();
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
                                __ut_case.test_gamble_insufficient_funds_pays_nothing(),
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
                        __ut_result.finish_test("test_gamble_insufficient_funds_pays_nothing (tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing)", "tests.test_worldbox_economy.TestGamble.test_gamble_insufficient_funds_pays_nothing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_loss_recycles_bet",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_loss_recycles_bet (tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_loss_recycles_bet (tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet)", "tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet"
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
                                __ut_case.test_gamble_loss_recycles_bet(),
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
                        __ut_result.finish_test("test_gamble_loss_recycles_bet (tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet)", "tests.test_worldbox_economy.TestGamble.test_gamble_loss_recycles_bet", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_missing_payout_is_invalid_op",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_missing_payout_is_invalid_op (tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_missing_payout_is_invalid_op (tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op)", "tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op".to_string();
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
                                __ut_case.test_gamble_missing_payout_is_invalid_op(),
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
                        __ut_result.finish_test("test_gamble_missing_payout_is_invalid_op (tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op)", "tests.test_worldbox_economy.TestGamble.test_gamble_missing_payout_is_invalid_op", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_reason_whitelist",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_reason_whitelist (tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_reason_whitelist (tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist)", "tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist"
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
                                __ut_case.test_gamble_reason_whitelist(),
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
                        __ut_result.finish_test("test_gamble_reason_whitelist (tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist)", "tests.test_worldbox_economy.TestGamble.test_gamble_reason_whitelist", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_win_capped_by_bankroll",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_win_capped_by_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_win_capped_by_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll)", "tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll".to_string();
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
                                __ut_case.test_gamble_win_capped_by_bankroll(),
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
                        __ut_result.finish_test("test_gamble_win_capped_by_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll)", "tests.test_worldbox_economy.TestGamble.test_gamble_win_capped_by_bankroll", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamble",
                        "test_gamble_win_pays_profit_from_bankroll",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gamble_win_pays_profit_from_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gamble_win_pays_profit_from_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll)", "tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamble::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll".to_string();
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
                                __ut_case.test_gamble_win_pays_profit_from_bankroll(),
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
                        __ut_result.finish_test("test_gamble_win_pays_profit_from_bankroll (tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll)", "tests.test_worldbox_economy.TestGamble.test_gamble_win_pays_profit_from_bankroll", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamblePrepaid",
                "test_prepaid_credit_failure_does_not_refund_bet",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamblePrepaid",
                "test_prepaid_loss_recycles_without_debit",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamblePrepaid",
                "test_prepaid_new_reasons_accepted",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamblePrepaid",
                "test_prepaid_partial_return_recycles_difference",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestGamblePrepaid",
                "test_prepaid_win_pays_stake_and_profit",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamblePrepaid",
                        "test_prepaid_credit_failure_does_not_refund_bet",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_prepaid_credit_failure_does_not_refund_bet (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_prepaid_credit_failure_does_not_refund_bet (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamblePrepaid::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet".to_string();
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
                                __ut_case.test_prepaid_credit_failure_does_not_refund_bet(),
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
                        __ut_result.finish_test("test_prepaid_credit_failure_does_not_refund_bet (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_credit_failure_does_not_refund_bet", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamblePrepaid",
                        "test_prepaid_loss_recycles_without_debit",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_prepaid_loss_recycles_without_debit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_prepaid_loss_recycles_without_debit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamblePrepaid::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit".to_string();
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
                                __ut_case.test_prepaid_loss_recycles_without_debit(),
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
                        __ut_result.finish_test("test_prepaid_loss_recycles_without_debit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_loss_recycles_without_debit", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamblePrepaid",
                        "test_prepaid_new_reasons_accepted",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_prepaid_new_reasons_accepted (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_prepaid_new_reasons_accepted (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamblePrepaid::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted".to_string();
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
                                __ut_case.test_prepaid_new_reasons_accepted(),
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
                        __ut_result.finish_test("test_prepaid_new_reasons_accepted (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_new_reasons_accepted", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamblePrepaid",
                        "test_prepaid_partial_return_recycles_difference",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_prepaid_partial_return_recycles_difference (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_prepaid_partial_return_recycles_difference (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamblePrepaid::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference".to_string();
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
                                __ut_case.test_prepaid_partial_return_recycles_difference(),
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
                        __ut_result.finish_test("test_prepaid_partial_return_recycles_difference (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_partial_return_recycles_difference", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestGamblePrepaid",
                        "test_prepaid_win_pays_stake_and_profit",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_prepaid_win_pays_stake_and_profit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_prepaid_win_pays_stake_and_profit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestGamblePrepaid::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit".to_string();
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
                                __ut_case.test_prepaid_win_pays_stake_and_profit(),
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
                        __ut_result.finish_test("test_prepaid_win_pays_stake_and_profit (tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit)", "tests.test_worldbox_economy.TestGamblePrepaid.test_prepaid_win_pays_stake_and_profit", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_busy_when_anything_handled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_full_batch_repolls_immediately",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestNextPollDelay",
                "test_idle_backs_off_exponentially_to_cap",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_busy_when_anything_handled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)", "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled".to_string();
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
                                __ut_case.test_busy_when_anything_handled();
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
                        __ut_result.finish_test("test_busy_when_anything_handled (tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled)", "tests.test_worldbox_economy.TestNextPollDelay.test_busy_when_anything_handled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_full_batch_repolls_immediately",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)", "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately".to_string();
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
                                __ut_case.test_full_batch_repolls_immediately();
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
                        __ut_result.finish_test("test_full_batch_repolls_immediately (tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately)", "tests.test_worldbox_economy.TestNextPollDelay.test_full_batch_repolls_immediately", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestNextPollDelay",
                        "test_idle_backs_off_exponentially_to_cap",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)", "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestNextPollDelay::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap".to_string();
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
                                __ut_case.test_idle_backs_off_exponentially_to_cap();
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
                        __ut_result.finish_test("test_idle_backs_off_exponentially_to_cap (tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap)", "tests.test_worldbox_economy.TestNextPollDelay.test_idle_backs_off_exponentially_to_cap", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_applied_entry_is_normalized",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_broken_entry_is_applying",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseApplied",
                "test_none_is_absent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_applied_entry_is_normalized",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)", "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized".to_string();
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
                                __ut_case.test_applied_entry_is_normalized();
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
                        __ut_result.finish_test("test_applied_entry_is_normalized (tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized)", "tests.test_worldbox_economy.TestParseApplied.test_applied_entry_is_normalized", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_broken_entry_is_applying",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)", "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying".to_string();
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
                                __ut_case.test_broken_entry_is_applying();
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
                        __ut_result.finish_test("test_broken_entry_is_applying (tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying)", "tests.test_worldbox_economy.TestParseApplied.test_broken_entry_is_applying", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseApplied",
                        "test_none_is_absent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)", "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseApplied::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent"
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
                                __ut_case.test_none_is_absent();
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
                        __ut_result.finish_test("test_none_is_absent (tests.test_worldbox_economy.TestParseApplied.test_none_is_absent)", "tests.test_worldbox_economy.TestParseApplied.test_none_is_absent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseOp",
                "test_accepts_dict_and_json_string",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestParseOp",
                "test_rejects_broken_values",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseOp",
                        "test_accepts_dict_and_json_string",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)", "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseOp::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string".to_string();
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
                                __ut_case.test_accepts_dict_and_json_string();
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
                        __ut_result.finish_test("test_accepts_dict_and_json_string (tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string)", "tests.test_worldbox_economy.TestParseOp.test_accepts_dict_and_json_string", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestParseOp",
                        "test_rejects_broken_values",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)", "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestParseOp::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values"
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
                                __ut_case.test_rejects_broken_values();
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
                        __ut_result.finish_test("test_rejects_broken_values (tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values)", "tests.test_worldbox_economy.TestParseOp.test_rejects_broken_values", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_full_scan_prunes_terminal_ops",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_metrics_are_batched_until_flush",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestPendingFastPath",
                "test_poll_uses_matching_not_full_scan",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_full_scan_prunes_terminal_ops",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)", "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops".to_string();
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
                                __ut_case.test_full_scan_prunes_terminal_ops(),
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
                        __ut_result.finish_test("test_full_scan_prunes_terminal_ops (tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops)", "tests.test_worldbox_economy.TestPendingFastPath.test_full_scan_prunes_terminal_ops", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_metrics_are_batched_until_flush",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)", "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush".to_string();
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
                                __ut_case.test_metrics_are_batched_until_flush(),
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
                        __ut_result.finish_test("test_metrics_are_batched_until_flush (tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush)", "tests.test_worldbox_economy.TestPendingFastPath.test_metrics_are_batched_until_flush", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestPendingFastPath",
                        "test_poll_uses_matching_not_full_scan",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)", "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestPendingFastPath::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan".to_string();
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
                                __ut_case.test_poll_uses_matching_not_full_scan(),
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
                        __ut_result.finish_test("test_poll_uses_matching_not_full_scan (tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan)", "tests.test_worldbox_economy.TestPendingFastPath.test_poll_uses_matching_not_full_scan", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_batch_is_bounded",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_fresh_claim_blocks_and_stale_claim_reclaims",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_invalid_ops_are_tombstoned_and_queue_drains",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_kv_failure_returns_zero_and_recovers",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_non_pending_records_are_untouched",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_wallet_missing_leaves_ops_pending",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestQueueBehavior",
                "test_wallet_provider_raising_is_absorbed",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_batch_is_bounded",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_batch_is_bounded (tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_batch_is_bounded (tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded)", "tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded"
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
                                __ut_case.test_batch_is_bounded(),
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
                        __ut_result.finish_test("test_batch_is_bounded (tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded)", "tests.test_worldbox_economy.TestQueueBehavior.test_batch_is_bounded", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_fresh_claim_blocks_and_stale_claim_reclaims",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_fresh_claim_blocks_and_stale_claim_reclaims (tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_fresh_claim_blocks_and_stale_claim_reclaims (tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims)", "tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims".to_string();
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
                                __ut_case.test_fresh_claim_blocks_and_stale_claim_reclaims(),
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
                        __ut_result.finish_test("test_fresh_claim_blocks_and_stale_claim_reclaims (tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims)", "tests.test_worldbox_economy.TestQueueBehavior.test_fresh_claim_blocks_and_stale_claim_reclaims", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_invalid_ops_are_tombstoned_and_queue_drains",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_ops_are_tombstoned_and_queue_drains (tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_ops_are_tombstoned_and_queue_drains (tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains)", "tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains".to_string();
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
                                __ut_case.test_invalid_ops_are_tombstoned_and_queue_drains(),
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
                        __ut_result.finish_test("test_invalid_ops_are_tombstoned_and_queue_drains (tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains)", "tests.test_worldbox_economy.TestQueueBehavior.test_invalid_ops_are_tombstoned_and_queue_drains", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_kv_failure_returns_zero_and_recovers",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_kv_failure_returns_zero_and_recovers (tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_kv_failure_returns_zero_and_recovers (tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers)", "tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers".to_string();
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
                                __ut_case.test_kv_failure_returns_zero_and_recovers(),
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
                        __ut_result.finish_test("test_kv_failure_returns_zero_and_recovers (tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers)", "tests.test_worldbox_economy.TestQueueBehavior.test_kv_failure_returns_zero_and_recovers", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_non_pending_records_are_untouched",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_non_pending_records_are_untouched (tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_non_pending_records_are_untouched (tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched)", "tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched".to_string();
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
                                __ut_case.test_non_pending_records_are_untouched(),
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
                        __ut_result.finish_test("test_non_pending_records_are_untouched (tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched)", "tests.test_worldbox_economy.TestQueueBehavior.test_non_pending_records_are_untouched", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_wallet_missing_leaves_ops_pending",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_wallet_missing_leaves_ops_pending (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_wallet_missing_leaves_ops_pending (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending)", "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending".to_string();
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
                                __ut_case.test_wallet_missing_leaves_ops_pending(),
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
                        __ut_result.finish_test("test_wallet_missing_leaves_ops_pending (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending)", "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_missing_leaves_ops_pending", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestQueueBehavior",
                        "test_wallet_provider_raising_is_absorbed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_wallet_provider_raising_is_absorbed (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_wallet_provider_raising_is_absorbed (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed)", "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestQueueBehavior::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed".to_string();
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
                                __ut_case.test_wallet_provider_raising_is_absorbed(),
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
                        __ut_result.finish_test("test_wallet_provider_raising_is_absorbed (tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed)", "tests.test_worldbox_economy.TestQueueBehavior.test_wallet_provider_raising_is_absorbed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSpend",
                "test_idempotent_rerun",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSpend",
                "test_spend_insufficient_funds",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSpend",
                "test_spend_success",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSpend",
                        "test_idempotent_rerun",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_idempotent_rerun (tests.test_worldbox_economy.TestSpend.test_idempotent_rerun)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_idempotent_rerun (tests.test_worldbox_economy.TestSpend.test_idempotent_rerun)", "tests.test_worldbox_economy.TestSpend.test_idempotent_rerun", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSpend::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestSpend.test_idempotent_rerun"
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
                                __ut_case.test_idempotent_rerun(),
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
                        __ut_result.finish_test("test_idempotent_rerun (tests.test_worldbox_economy.TestSpend.test_idempotent_rerun)", "tests.test_worldbox_economy.TestSpend.test_idempotent_rerun", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSpend",
                        "test_spend_insufficient_funds",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_spend_insufficient_funds (tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_spend_insufficient_funds (tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds)", "tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSpend::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds"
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
                                __ut_case.test_spend_insufficient_funds(),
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
                        __ut_result.finish_test("test_spend_insufficient_funds (tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds)", "tests.test_worldbox_economy.TestSpend.test_spend_insufficient_funds", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSpend",
                        "test_spend_success",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_spend_success (tests.test_worldbox_economy.TestSpend.test_spend_success)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_spend_success (tests.test_worldbox_economy.TestSpend.test_spend_success)", "tests.test_worldbox_economy.TestSpend.test_spend_success", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSpend::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestSpend.test_spend_success".to_string();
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
                                __ut_case.test_spend_success(),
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
                        __ut_result.finish_test("test_spend_success (tests.test_worldbox_economy.TestSpend.test_spend_success)", "tests.test_worldbox_economy.TestSpend.test_spend_success", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSteal",
                "test_steal_actor_created_with_starting_balance",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSteal",
                "test_steal_capped_by_victim_balance",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSteal",
                "test_steal_moves_from_victim_to_actor",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestSteal",
                "test_steal_zero_balance_records_zero",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSteal",
                        "test_steal_actor_created_with_starting_balance",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_steal_actor_created_with_starting_balance (tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_steal_actor_created_with_starting_balance (tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance)", "tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSteal::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance".to_string();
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
                                __ut_case.test_steal_actor_created_with_starting_balance(),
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
                        __ut_result.finish_test("test_steal_actor_created_with_starting_balance (tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance)", "tests.test_worldbox_economy.TestSteal.test_steal_actor_created_with_starting_balance", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSteal",
                        "test_steal_capped_by_victim_balance",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_steal_capped_by_victim_balance (tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_steal_capped_by_victim_balance (tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance)", "tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSteal::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance".to_string();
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
                                __ut_case.test_steal_capped_by_victim_balance(),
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
                        __ut_result.finish_test("test_steal_capped_by_victim_balance (tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance)", "tests.test_worldbox_economy.TestSteal.test_steal_capped_by_victim_balance", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSteal",
                        "test_steal_moves_from_victim_to_actor",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_steal_moves_from_victim_to_actor (tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_steal_moves_from_victim_to_actor (tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor)", "tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSteal::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor".to_string();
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
                                __ut_case.test_steal_moves_from_victim_to_actor(),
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
                        __ut_result.finish_test("test_steal_moves_from_victim_to_actor (tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor)", "tests.test_worldbox_economy.TestSteal.test_steal_moves_from_victim_to_actor", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestSteal",
                        "test_steal_zero_balance_records_zero",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_steal_zero_balance_records_zero (tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_steal_zero_balance_records_zero (tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero)", "tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestSteal::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero".to_string();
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
                                __ut_case.test_steal_zero_balance_records_zero(),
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
                        __ut_result.finish_test("test_steal_zero_balance_records_zero (tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero)", "tests.test_worldbox_economy.TestSteal.test_steal_zero_balance_records_zero", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestTransfer",
                "test_transfer_insufficient_in_fallback",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestTransfer",
                "test_transfer_rpc_error_fails_without_moving",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestTransfer",
                "test_transfer_rpc_unavailable_falls_back",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_worldbox_economy",
                "TestTransfer",
                "test_transfer_via_rpc",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestTransfer",
                        "test_transfer_insufficient_in_fallback",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transfer_insufficient_in_fallback (tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transfer_insufficient_in_fallback (tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback)", "tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestTransfer::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback".to_string();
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
                                __ut_case.test_transfer_insufficient_in_fallback(),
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
                        __ut_result.finish_test("test_transfer_insufficient_in_fallback (tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback)", "tests.test_worldbox_economy.TestTransfer.test_transfer_insufficient_in_fallback", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestTransfer",
                        "test_transfer_rpc_error_fails_without_moving",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transfer_rpc_error_fails_without_moving (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transfer_rpc_error_fails_without_moving (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving)", "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestTransfer::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving".to_string();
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
                                __ut_case.test_transfer_rpc_error_fails_without_moving(),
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
                        __ut_result.finish_test("test_transfer_rpc_error_fails_without_moving (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving)", "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_error_fails_without_moving", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestTransfer",
                        "test_transfer_rpc_unavailable_falls_back",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transfer_rpc_unavailable_falls_back (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transfer_rpc_unavailable_falls_back (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back)", "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestTransfer::new();
                        __ut_case.__base.test_id = "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back".to_string();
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
                                __ut_case.test_transfer_rpc_unavailable_falls_back(),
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
                        __ut_result.finish_test("test_transfer_rpc_unavailable_falls_back (tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back)", "tests.test_worldbox_economy.TestTransfer.test_transfer_rpc_unavailable_falls_back", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_worldbox_economy",
                        "TestTransfer",
                        "test_transfer_via_rpc",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_transfer_via_rpc (tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_transfer_via_rpc (tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc)", "tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = TestTransfer::new();
                        __ut_case.__base.test_id =
                            "tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc"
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
                                __ut_case.test_transfer_via_rpc(),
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
                        __ut_result.finish_test("test_transfer_via_rpc (tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc)", "tests.test_worldbox_economy.TestTransfer.test_transfer_via_rpc", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
