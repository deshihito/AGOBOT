//! WORLD BOX Discord 連携（ディレクトリ公開＋受信リレー）のテスト。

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

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    __xlate_value_str(v)
}
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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

// import asyncio (mapped)

// import json (mapped)

// import time (mapped)

// project import `core.general.circulation` resolved via crate::

pub const GID: &str = "111111111111111111";

pub const CID: &str = "222222222222222222";

pub const CID2: &str = "333333333333333333";

pub const GLOBAL_CID: &str = "444444444444444444";

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeKV {
    pub records: Option<Value>,
}
impl FakeKV {
    pub fn __xlate_placeholder() -> Self {
        Self { records: None }
    }
    pub fn new(records: Value) -> Self {
        let mut __this = Self { records: None };
        __this.records = Some(
            serde_json::to_value(
                &({
                    let __v = (records).clone();
                    if __truthy(&(__v)) {
                        __v
                    } else {
                        serde_json::Value::Object(vec![].into_iter().collect())
                    }
                }),
            )
            .unwrap_or(serde_json::Value::Null),
        );
        __this
    }
    pub async fn load_one<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `load_one` has unannotated parameter `key`")
    }
    pub async fn set<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `set` has unannotated parameter `key`")
    }
}

pub fn make_worker(
    nations: &Value,
    settings: &Value,
    directory: &Value,
    board: &Value,
    guild_channels: Option<Vec<(String, Vec<Value>)>>,
    global_ids: Option<HashSet<String>>,
) -> (
    crate::core::general::circulation::worldbox_discord::WorldBoxDiscordWorker,
    HashMap<String, FakeKV>,
) {
    let mut kvs = HashMap::from([
        ("directory".to_string(), FakeKV::new(directory.clone())),
        ("nations".to_string(), FakeKV::new(nations.clone())),
        ("settings".to_string(), FakeKV::new(settings.clone())),
        ("board".to_string(), FakeKV::new(board.clone())),
    ]);
    let mut worker =
        crate::core::general::circulation::worldbox_discord::WorldBoxDiscordWorker::new(
            &(serde_json::to_value(
                &((kvs)
                    .get("directory")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "directory")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("nations")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "nations")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("settings")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "settings")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("board")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "board")))
                    .clone()),
            )
            .unwrap()),
            || {
                let __v = (guild_channels).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    {
                        let __src: Vec<(String, Vec<Value>)> = (__v.unwrap());
                        __src
                            .into_iter()
                            .map(|__x| serde_json::to_value(&(__x)).unwrap())
                            .collect::<Vec<Value>>()
                    }
                } else {
                    {
                        let __src: Vec<String> = (vec![]);
                        __src
                            .into_iter()
                            .map(|__x| serde_json::to_value(&(__x)).unwrap())
                            .collect::<Vec<Value>>()
                    }
                }
            },
            || {
                let __v = (global_ids).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    {
                        let __src: HashSet<String> = (__v.unwrap());
                        __src
                            .into_iter()
                            .map(|__x| serde_json::to_value(&(__x)).unwrap())
                            .collect::<HashSet<Value>>()
                    }
                } else {
                    std::collections::HashSet::new()
                }
            },
        );
    (worker, kvs)
}

pub fn snapshot(over: HashMap<String, Value>) -> Value {
    let mut base = serde_json::Value::Object(
        vec![
            (
                ("guild_id").to_string(),
                serde_json::to_value(&(GID)).unwrap(),
            ),
            (
                ("channel_id").to_string(),
                serde_json::to_value(&(CID)).unwrap(),
            ),
            (
                ("message_id").to_string(),
                serde_json::to_value(&("555555555555555555")).unwrap(),
            ),
            (
                ("author_name").to_string(),
                serde_json::to_value(&("でし")).unwrap(),
            ),
            (
                ("author_is_bot").to_string(),
                serde_json::to_value(&(false)).unwrap(),
            ),
            (
                ("is_webhook").to_string(),
                serde_json::to_value(&(false)).unwrap(),
            ),
            (
                ("content").to_string(),
                serde_json::to_value(&("やあ")).unwrap(),
            ),
            (
                ("at_ms").to_string(),
                serde_json::to_value(
                    &((std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64()
                        * 1000.0) as i64),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    {
        let __src = serde_json::to_value(&(over)).unwrap();
        if let Some(__o) = __src.as_object() {
            for (__k, __v) in __o {
                (base)
                    .as_object_mut()
                    .unwrap()
                    .insert(__k.clone(), __v.clone());
            }
        }
    };
    base
}

pub fn test_build_directory_entry_caps_and_global() {
    let mut channels = vec![
        serde_json::Value::Object(
            vec![
                (("id").to_string(), serde_json::to_value(&(CID)).unwrap()),
                (
                    ("name").to_string(),
                    serde_json::to_value(&("general")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ),
        serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&(GLOBAL_CID)).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(&("global-chat")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ),
    ];
    channels.extend(
        (0..150)
            .collect::<Vec<i64>>()
            .iter()
            .map(|i| {
                serde_json::Value::Object(
                    vec![
                        (
                            ("id").to_string(),
                            serde_json::to_value(
                                &(format!("9000000000000000{}", __xlate_pyformat_i64((*i), "02d"))),
                            )
                            .unwrap(),
                        ),
                        (
                            ("name").to_string(),
                            serde_json::to_value(&(format!("ch{}", (*i)))).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect::<Vec<_>>(),
    );
    let mut entry = crate::core::general::circulation::worldbox_discord::build_directory_entry(
        channels,
        std::collections::HashSet::from([GLOBAL_CID.to_string()]),
        123,
    );
    if !(__len(
        &(entry)
            .get("channels")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channels")))
            .clone(),
    ) == crate::core::general::circulation::worldbox_discord::MAX_CHANNELS)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &(entry)
            .get("globalChatChannelId")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "globalChatChannelId")))
            .clone(),
        &serde_json::to_value(&(GLOBAL_CID)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &(entry)
            .get("updatedAt")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "updatedAt")))
            .clone(),
        &serde_json::to_value(&(123)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry2 = crate::core::general::circulation::worldbox_discord::build_directory_entry(
        channels,
        std::collections::HashSet::from(["999999999999999999".to_string()]),
        1,
    );
    if !(__xlate_value_compare(
        "is",
        &(entry2)
            .get("globalChatChannelId")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "globalChatChannelId")))
            .clone(),
        &{
            let _ = (());
            serde_json::Value::Null
        },
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry3 = crate::core::general::circulation::worldbox_discord::build_directory_entry(
        vec![
            serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&("abc")).unwrap()),
                    (("name").to_string(), serde_json::to_value(&("x")).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(CID)).unwrap()),
                    (("name").to_string(), serde_json::to_value(&("ok")).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
        ],
        {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| __str_of(&(__x)))
                .collect::<HashSet<String>>()
        },
        1,
    );
    if !({
        let __v = ((entry3)
            .get("channels")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channels")))
            .clone());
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
    .map(|c| {
        (c).get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone()
    })
    .collect::<Vec<_>>()
        == vec![CID.to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_parse_nation_guild_ids() {
    let mut raw = serde_json::to_string(&serde_json::Value::Object(
        vec![
            (("v").to_string(), serde_json::to_value(&(1)).unwrap()),
            (
                ("nations").to_string(),
                (serde_json::Value::Object(
                    vec![
                        (
                            (GID).to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    ("guildId").to_string(),
                                    serde_json::to_value(&(GID)).unwrap(),
                                )]
                                .into_iter()
                                .collect(),
                            ))
                            .clone(),
                        ),
                        (
                            (CID).to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    ("guildId").to_string(),
                                    serde_json::to_value(&(CID)).unwrap(),
                                )]
                                .into_iter()
                                .collect(),
                            ))
                            .clone(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .clone(),
            ),
        ]
        .into_iter()
        .collect(),
    ))
    .unwrap();
    if !(crate::core::general::circulation::worldbox_discord::parse_nation_guild_ids(
        &(serde_json::to_value(&(raw)).unwrap()),
    ) == std::collections::HashSet::from([GID.to_string(), CID.to_string()]))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_nation_guild_ids({
        let _ = (());
        &serde_json::Value::Null
    }) == std::collections::HashSet::new())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_nation_guild_ids(
        &(serde_json::Value::String(("not json").to_string())),
    ) == std::collections::HashSet::new())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_nation_guild_ids(
        &(serde_json::Value::Object(
            vec![(
                ("nations").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            )]
            .into_iter()
            .collect(),
        )),
    ) == std::collections::HashSet::new())
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_only_for_nations() {
    let mut nations = serde_json::Value::Object(
        vec![(
            ("nations").to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (("v").to_string(), serde_json::to_value(&(1)).unwrap()),
                        (
                            ("nations").to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    (GID).to_string(),
                                    (serde_json::Value::Object(
                                        vec![(
                                            ("guildId").to_string(),
                                            serde_json::to_value(&(GID)).unwrap(),
                                        )]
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
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut guild_channels = vec![
        (
            GID.to_string(),
            vec![
                serde_json::Value::Object(
                    vec![
                        (("id").to_string(), serde_json::to_value(&(CID)).unwrap()),
                        (
                            ("name").to_string(),
                            serde_json::to_value(&("general")).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
                serde_json::Value::Object(
                    vec![
                        (
                            ("id").to_string(),
                            serde_json::to_value(&(GLOBAL_CID)).unwrap(),
                        ),
                        (
                            ("name").to_string(),
                            serde_json::to_value(&("global-chat")).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            ],
        ),
        (
            CID2.to_string(),
            vec![serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(CID)).unwrap()),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&("other")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )],
        ),
    ];
    let (mut worker, mut kvs) = make_worker(
        &(nations),
        {
            let _ = (());
            &serde_json::Value::Null
        },
        {
            let _ = (());
            &serde_json::Value::Null
        },
        {
            let _ = (());
            &serde_json::Value::Null
        },
        Some(guild_channels),
        Some(std::collections::HashSet::from([GLOBAL_CID.to_string()])),
    );
    let mut published = __xlate_block_on(worker.publish_directory_once());
    if !(published == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry = serde_json::from_str::<serde_json::Value>(
        &(((kvs)
            .get("directory")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "directory")))
            .clone()
            .records)
            .as_ref()
            .expect("NoneType is not subscriptable"))
        .get(GID)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", GID)))
        .clone(),
    )
    .unwrap();
    if !(__xlate_value_compare(
        "==",
        &(entry)
            .get("globalChatChannelId")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "globalChatChannelId")))
            .clone(),
        &serde_json::to_value(&(GLOBAL_CID)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !({
        let __v = ((entry)
            .get("channels")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channels")))
            .clone());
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
    .map(|c| {
        (c).get("name")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
            .clone()
    })
    .collect::<Vec<_>>()
        == vec!["general".to_string(), "global-chat".to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "not-in",
        &serde_json::to_value(&(CID2)).unwrap(),
        &((kvs)
            .get("directory")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "directory")))
            .clone()
            .records)
            .unwrap_or(serde_json::Value::Null),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_parse_union_link_modes_and_legacy() {
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![(
                ("mode").to_string(),
                serde_json::to_value(&("global")).unwrap(),
            )]
            .into_iter()
            .collect(),
        )),
    ) == ("global".to_string(), ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![
                (
                    ("mode").to_string(),
                    serde_json::to_value(&("channel")).unwrap(),
                ),
                (
                    ("channelId").to_string(),
                    serde_json::to_value(&(CID)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
    ) == ("channel".to_string(), CID.to_string()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![
                (
                    ("mode").to_string(),
                    serde_json::to_value(&("channel")).unwrap(),
                ),
                (
                    ("channelId").to_string(),
                    serde_json::to_value(&("x")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
    ) == ("none".to_string(), ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![(
                ("mode").to_string(),
                serde_json::to_value(&("none")).unwrap(),
            )]
            .into_iter()
            .collect(),
        )),
    ) == ("none".to_string(), ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![(
                ("chatChannelId").to_string(),
                serde_json::to_value(&(CID)).unwrap(),
            )]
            .into_iter()
            .collect(),
        )),
    ) == ("channel".to_string(), CID.to_string()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::Value::Object(
            vec![(
                ("chatChannelId").to_string(),
                serde_json::to_value(&("")).unwrap(),
            )]
            .into_iter()
            .collect(),
        )),
    ) == ("none".to_string(), ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link({
        let _ = (());
        &serde_json::Value::Null
    }) == ("none".to_string(), ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::parse_union_link(
        &(serde_json::to_value(
            &(serde_json::to_string(&serde_json::Value::Object(
                vec![
                    (
                        ("mode").to_string(),
                        serde_json::to_value(&("channel")).unwrap(),
                    ),
                    (
                        ("channelId").to_string(),
                        serde_json::to_value(&(CID)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ))
            .unwrap()),
        )
        .unwrap()),
    ) == ("channel".to_string(), CID.to_string()))
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_resolve_receive_channel() {
    let mut directory = serde_json::Value::Object(
        vec![
            (
                ("channels").to_string(),
                serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
            ),
            (
                ("globalChatChannelId").to_string(),
                serde_json::to_value(&(GLOBAL_CID)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if !(__xlate_value_compare(
        "==",
        &serde_json::to_value(
            &(crate::core::general::circulation::worldbox_discord::resolve_receive_channel_id(
                ("channel".to_string(), Some(CID.to_string())),
                { None },
            )),
        )
        .unwrap(),
        &serde_json::to_value(&(CID)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &serde_json::to_value(
            &(crate::core::general::circulation::worldbox_discord::resolve_receive_channel_id(
                ("global".to_string(), { None }),
                Some(directory),
            )),
        )
        .unwrap(),
        &serde_json::to_value(&(GLOBAL_CID)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::resolve_receive_channel_id(
        ("global".to_string(), { None }),
        { None },
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::resolve_receive_channel_id(
        ("none".to_string(), { None }),
        Some(directory),
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_sanitize_relay_text() {
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        ("hi <@123456789012345678> !").to_string(),
    )
    .as_str()
        == "hi !")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        ("<@&123456789012345678> <#222222222222222222>").to_string(),
    )
    .as_str()
        == "")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        ("@everyone やあ").to_string(),
    )
    .as_str()
        == "everyone やあ")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "a\n\nb\tc".to_string(),
    )
    .as_str()
        == "a b c")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        ("x").repeat((200).max(0) as usize),
    ))
    .chars()
    .count() as i64)
        == 120)
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_is_relay_text() {
    if !(crate::core::general::circulation::worldbox_discord::is_relay_text(
        ("**でし**（WORLD BOX ユニオン）: やあ").to_string(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!(crate::core::general::circulation::worldbox_discord::is_relay_text(
        "普通の投稿".to_string(),
    ))) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!(crate::core::general::circulation::worldbox_discord::is_relay_text(
        ("**でし**: やあ").to_string(),
    ))) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_append_board_entry_prunes_and_dedupes() {
    let mut now = ((std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0) as i64);
    let mut old = serde_json::Value::Object(
        vec![
            (("id").to_string(), serde_json::to_value(&("a")).unwrap()),
            (
                ("channel").to_string(),
                serde_json::to_value(&("union")).unwrap(),
            ),
            (
                ("text").to_string(),
                serde_json::to_value(&("old")).unwrap(),
            ),
            (
                ("at").to_string(),
                serde_json::to_value(
                    &(now
                        - crate::core::general::circulation::worldbox_discord::__data_BOARD_TTL_MS(
                        )
                        - 1),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut keep = serde_json::Value::Object(
        vec![
            (("id").to_string(), serde_json::to_value(&("b")).unwrap()),
            (
                ("channel").to_string(),
                serde_json::to_value(&("union")).unwrap(),
            ),
            (
                ("text").to_string(),
                serde_json::to_value(&("keep")).unwrap(),
            ),
            (
                ("at").to_string(),
                serde_json::to_value(&(now - 1000)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut entry = crate::core::general::circulation::worldbox_discord::build_board_entry(
        "1".to_string(),
        GID.to_string(),
        "n".to_string(),
        "t".to_string(),
        now,
    );
    let mut board = crate::core::general::circulation::worldbox_discord::append_board_entry(
        vec![old, keep],
        &(entry),
        now,
    );
    if !(board
        .iter()
        .map(|e| {
            (*e).get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()
        })
        .collect::<Vec<_>>()
        == vec![
            (entry)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone(),
            serde_json::Value::String(("b").to_string()),
        ])
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut board2 = crate::core::general::circulation::worldbox_discord::append_board_entry(
        board,
        &(entry),
        now,
    );
    if !(((board2).len() as i64) == 2) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &(entry)
            .get("source")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "source")))
            .clone(),
        &serde_json::to_value(&("discord")).unwrap(),
    ) && __xlate_value_compare(
        "==",
        &(entry)
            .get("channel")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel")))
            .clone(),
        &serde_json::to_value(&("union")).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_appends_to_board() {
    let mut settings = serde_json::Value::Object(
        vec![(
            (GID).to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (
                            ("mode").to_string(),
                            serde_json::to_value(&("channel")).unwrap(),
                        ),
                        (
                            ("channelId").to_string(),
                            serde_json::to_value(&(CID)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut board = serde_json::Value::Object(
        vec![(
            (format!("union:{}", GID)).to_string(),
            serde_json::to_value(&(serde_json::to_string(&vec![]).unwrap())).unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let (mut worker, mut kvs) = make_worker(
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(settings),
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(board),
        { None },
        { None },
    );
    if !(__xlate_block_on(worker.handle_message(&(snapshot(HashMap::new())))) == true) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entries = serde_json::from_str::<serde_json::Value>(
        &(((kvs)
            .get("board")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "board")))
            .clone()
            .records)
            .as_ref()
            .expect("NoneType is not subscriptable"))
        .get(format!("union:{}", GID).as_str())
        .unwrap_or_else(|| {
            __xlate_raise(
                "KeyError",
                format!("'{}'", format!("union:{}", GID).as_str()),
            )
        })
        .clone(),
    )
    .unwrap();
    if !(__len(&entries) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((entries)
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone())
        .get("source")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "source")))
        .clone(),
        &serde_json::to_value(&("discord")).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((entries)
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone())
        .get("text")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
        .clone(),
        &serde_json::to_value(&("やあ")).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &((entries)
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone())
        .get("guildId")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guildId")))
        .clone(),
        &serde_json::to_value(&(GID)).unwrap(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_filters() {
    let mut settings = serde_json::Value::Object(
        vec![(
            (GID).to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (
                            ("mode").to_string(),
                            serde_json::to_value(&("channel")).unwrap(),
                        ),
                        (
                            ("channelId").to_string(),
                            serde_json::to_value(&(CID)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut board = serde_json::Value::Object(
        vec![(
            (format!("union:{}", GID)).to_string(),
            serde_json::to_value(&(serde_json::to_string(&vec![]).unwrap())).unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let (mut worker, mut kvs) = make_worker(
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(settings),
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(board),
        { None },
        { None },
    );
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "author_is_bot".to_string(),
            serde_json::to_value(&(true)).unwrap(),
        )]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "is_webhook".to_string(),
            serde_json::to_value(&(true)).unwrap(),
        )]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "content".to_string(),
            serde_json::Value::String(("**でし**（WORLD BOX ユニオン）: やあ").to_string()),
        )]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "channel_id".to_string(),
            serde_json::Value::String((CID2).to_string()),
        )]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "content".to_string(),
            serde_json::Value::String(("<@123456789012345678>").to_string()),
        )]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "==",
        &serde_json::from_str::<serde_json::Value>(
            &(((kvs)
                .get("board")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "board")))
                .clone()
                .records)
                .as_ref()
                .expect("NoneType is not subscriptable"))
            .get(format!("union:{}", GID).as_str())
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!("'{}'", format!("union:{}", GID).as_str()),
                )
            })
            .clone(),
        )
        .unwrap(),
        &serde_json::Value::Array(vec![]),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_global_mode_uses_directory() {
    let mut settings = serde_json::Value::Object(
        vec![(
            (GID).to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![(
                        ("mode").to_string(),
                        serde_json::to_value(&("global")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut directory = serde_json::Value::Object(
        vec![(
            (GID).to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (
                            ("channels").to_string(),
                            serde_json::to_value(
                                &(vec![serde_json::Value::Object(
                                    vec![
                                        (
                                            ("id").to_string(),
                                            serde_json::to_value(&(GLOBAL_CID)).unwrap(),
                                        ),
                                        (
                                            ("name").to_string(),
                                            serde_json::to_value(&("global-chat")).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                )]),
                            )
                            .unwrap(),
                        ),
                        (
                            ("globalChatChannelId").to_string(),
                            serde_json::to_value(&(GLOBAL_CID)).unwrap(),
                        ),
                        (
                            ("updatedAt").to_string(),
                            serde_json::to_value(&(1)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut board = serde_json::Value::Object(
        vec![(
            (format!("union:{}", GID)).to_string(),
            serde_json::to_value(&(serde_json::to_string(&vec![]).unwrap())).unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let (mut worker, mut kvs) = make_worker(
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(settings),
        &(directory),
        &(board),
        { None },
        { None },
    );
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([(
            "channel_id".to_string(),
            serde_json::Value::String((GLOBAL_CID).to_string()),
        )]))),
    )) == true)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(
        &(snapshot(HashMap::from([
            (
                "channel_id".to_string(),
                serde_json::Value::String((CID).to_string()),
            ),
            (
                "message_id".to_string(),
                serde_json::Value::String(("666666666666666666").to_string()),
            ),
        ]))),
    )) == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entries = serde_json::from_str::<serde_json::Value>(
        &(((kvs)
            .get("board")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "board")))
            .clone()
            .records)
            .as_ref()
            .expect("NoneType is not subscriptable"))
        .get(format!("union:{}", GID).as_str())
        .unwrap_or_else(|| {
            __xlate_raise(
                "KeyError",
                format!("'{}'", format!("union:{}", GID).as_str()),
            )
        })
        .clone(),
    )
    .unwrap();
    if !(__len(&entries) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_no_link() {
    let mut board = serde_json::Value::Object(
        vec![(
            (format!("union:{}", GID)).to_string(),
            serde_json::to_value(&(serde_json::to_string(&vec![]).unwrap())).unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let (mut worker, mut kvs) = make_worker(
        {
            let _ = (());
            &serde_json::Value::Null
        },
        {
            let _ = (());
            &serde_json::Value::Null
        },
        {
            let _ = (());
            &serde_json::Value::Null
        },
        &(board),
        { None },
        { None },
    );
    if !(__xlate_block_on(worker.handle_message(&(snapshot(HashMap::new())))) == false) {
        __xlate_raise("AssertionError", String::new());
    }
}

// UNIMPLEMENTED: class SlowBoardKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_discord.py:199:0)

pub fn test_handle_message_concurrent_posts_do_not_lose_entries() {
    let mut settings = serde_json::Value::Object(
        vec![(
            (GID).to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (
                            ("mode").to_string(),
                            serde_json::to_value(&("channel")).unwrap(),
                        ),
                        (
                            ("channelId").to_string(),
                            serde_json::to_value(&(CID)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut board_kv = SlowBoardKV::new(serde_json::Value::Object(
        vec![(
            (format!("union:{}", GID)).to_string(),
            serde_json::to_value(&(serde_json::to_string(&vec![]).unwrap())).unwrap(),
        )]
        .into_iter()
        .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_discord::WorldBoxDiscordWorker::new(
            &(serde_json::to_value(&(FakeKV::new(serde_json::Value::Null))).unwrap()),
            &(serde_json::to_value(&(FakeKV::new(serde_json::Value::Null))).unwrap()),
            &(serde_json::to_value(&(FakeKV::new(settings))).unwrap()),
            &(serde_json::to_value(&(board_kv)).unwrap()),
            || vec![],
            || std::collections::HashSet::new(),
        );
    // UNIMPLEMENTED: return type of `run` cannot be determined uniquely from its return statements (tests/test_worldbox_discord.py:225:4)
    if !(__xlate_block_on(run()) == vec![true, true, true]) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entries = serde_json::from_str::<serde_json::Value>(
        &((board_kv.__base.records)
            .as_ref()
            .expect("NoneType is not subscriptable"))
        .get(format!("union:{}", GID).as_str())
        .unwrap_or_else(|| {
            __xlate_raise(
                "KeyError",
                format!("'{}'", format!("union:{}", GID).as_str()),
            )
        })
        .clone(),
    )
    .unwrap();
    if !({
        let mut __v = {
            let __v = (entries);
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
        .map(|e| {
            (e).get("text")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
                .clone()
        })
        .clone();
        let __rev = false;
        __v.sort_by(|__a, __b| {
            let __o = __a.cmp(__b);
            if __rev {
                __o.reverse()
            } else {
                __o
            }
        });
        __v
    } == vec![
        "1通目".to_string(),
        "2通目".to_string(),
        "3通目".to_string(),
    ]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_survives_provider_failure() {
    let mut nations = serde_json::Value::Object(
        vec![(
            ("nations").to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (("v").to_string(), serde_json::to_value(&(1)).unwrap()),
                        (
                            ("nations").to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    (GID).to_string(),
                                    (serde_json::Value::Object(
                                        vec![(
                                            ("guildId").to_string(),
                                            serde_json::to_value(&(GID)).unwrap(),
                                        )]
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
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut kvs = HashMap::from([
        (
            "directory".to_string(),
            FakeKV::new(serde_json::Value::Object(vec![].into_iter().collect())),
        ),
        ("nations".to_string(), FakeKV::new(nations)),
        (
            "settings".to_string(),
            FakeKV::new(serde_json::Value::Object(vec![].into_iter().collect())),
        ),
        (
            "board".to_string(),
            FakeKV::new(serde_json::Value::Object(vec![].into_iter().collect())),
        ),
    ]);
    fn boom() {
        __xlate_raise("RuntimeError", format!("{}", "discord down"));
    }
    let mut worker =
        crate::core::general::circulation::worldbox_discord::WorldBoxDiscordWorker::new(
            &(serde_json::to_value(
                &((kvs)
                    .get("directory")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "directory")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("nations")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "nations")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("settings")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "settings")))
                    .clone()),
            )
            .unwrap()),
            &(serde_json::to_value(
                &((kvs)
                    .get("board")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "board")))
                    .clone()),
            )
            .unwrap()),
            boom,
            || std::collections::HashSet::new(),
        );
    if !(__xlate_block_on(worker.publish_directory_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_survives_write_failure() {
    let mut nations = serde_json::Value::Object(
        vec![(
            ("nations").to_string(),
            serde_json::to_value(
                &(serde_json::to_string(&serde_json::Value::Object(
                    vec![
                        (("v").to_string(), serde_json::to_value(&(1)).unwrap()),
                        (
                            ("nations").to_string(),
                            (serde_json::Value::Object(
                                vec![
                                    (
                                        (GID).to_string(),
                                        (serde_json::Value::Object(
                                            vec![(
                                                ("guildId").to_string(),
                                                serde_json::to_value(&(GID)).unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ))
                                        .clone(),
                                    ),
                                    (
                                        (CID2).to_string(),
                                        (serde_json::Value::Object(
                                            vec![(
                                                ("guildId").to_string(),
                                                serde_json::to_value(&(CID2)).unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ))
                                        .clone(),
                                    ),
                                ]
                                .into_iter()
                                .collect(),
                            ))
                            .clone(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
                .unwrap()),
            )
            .unwrap(),
        )]
        .into_iter()
        .collect(),
    );
    let mut guild_channels = vec![
        (
            GID.to_string(),
            vec![serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(CID)).unwrap()),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&("general")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )],
        ),
        (
            CID2.to_string(),
            vec![serde_json::Value::Object(
                vec![
                    (("id").to_string(), serde_json::to_value(&(CID2)).unwrap()),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&("other")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )],
        ),
    ];
    // UNIMPLEMENTED: class FlakyDirectoryKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_discord.py:271:4)
    let mut kvs = serde_json::Value::Object(
        vec![
            (
                ("directory").to_string(),
                serde_json::to_value(
                    &(FlakyDirectoryKV(serde_json::Value::Object(vec![].into_iter().collect()))),
                )
                .unwrap(),
            ),
            (
                ("nations").to_string(),
                serde_json::to_value(&(FakeKV::new(nations))).unwrap(),
            ),
            (
                ("settings").to_string(),
                serde_json::to_value(
                    &(FakeKV::new(serde_json::Value::Object(vec![].into_iter().collect()))),
                )
                .unwrap(),
            ),
            (
                ("board").to_string(),
                serde_json::to_value(
                    &(FakeKV::new(serde_json::Value::Object(vec![].into_iter().collect()))),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut worker =
        crate::core::general::circulation::worldbox_discord::WorldBoxDiscordWorker::new(
            &((kvs)
                .get("directory")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "directory")))
                .clone()),
            &((kvs)
                .get("nations")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "nations")))
                .clone()),
            &((kvs)
                .get("settings")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "settings")))
                .clone()),
            &((kvs)
                .get("board")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "board")))
                .clone()),
            || guild_channels,
            || std::collections::HashSet::new(),
        );
    if !(__xlate_block_on(worker.publish_directory_once()) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_value_compare(
        "in",
        &serde_json::to_value(&(CID2)).unwrap(),
        &(kvs)
            .get("directory")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "directory")))
            .clone()
            .get("records")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
}

fn main() {}
