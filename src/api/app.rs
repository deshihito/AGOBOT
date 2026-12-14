//! Private, allowlisted HTTP API for the local PostgreSQL instance.

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}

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
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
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

// from __future__ import annotations (compile-time only)

// import hmac (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import time (mapped)

// import contextlib (mapped)

// typing import (Any, Literal) (erased)

// UNIMPLEMENTED: import `fastapi` has no Rust mapping (api/app.py:12:0)

// UNIMPLEMENTED: import `pydantic` has no Rust mapping (api/app.py:13:0)

// UNIMPLEMENTED: import `psycopg` has no Rust mapping (api/app.py:14:0)

// UNIMPLEMENTED: import `psycopg` has no Rust mapping (api/app.py:15:0)

// UNIMPLEMENTED: import `psycopg.rows` has no Rust mapping (api/app.py:16:0)

// UNIMPLEMENTED: import `psycopg.types.json` has no Rust mapping (api/app.py:17:0)

// UNIMPLEMENTED: import `psycopg_pool` has no Rust mapping (api/app.py:18:0)

pub fn __data_log() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("api.app"))
}

pub fn __data_TABLES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "bot_kv".to_string(),
            "users".to_string(),
            "transaction_history".to_string(),
            "bump_rta_settings".to_string(),
            "bump_rta_records".to_string(),
            "bump_rta_worst_records".to_string(),
            "bump_rta_events".to_string(),
            "bump_rta_pending".to_string(),
            "bump_rta_reminders".to_string(),
            "jinrou_ratings".to_string(),
            "fujo_users".to_string(),
            "fujo_activities".to_string(),
            "playlists".to_string(),
            "user_music_playlists".to_string(),
            "party_game_ranking".to_string(),
            "party_game_monthly_ranking".to_string(),
            "luna_ai_memories".to_string(),
            "luna_ai_turns".to_string(),
            "lll_profiles".to_string(),
            "lll_battles".to_string(),
            "economy_pool_state".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_RPC_ARGUMENTS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("transfer_coins").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_sender_id".to_string(),
                            "p_receiver_id".to_string(),
                            "p_amount".to_string(),
                            "p_new_user_balance".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("record_bump_rta_best").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                            "p_completed_at".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("record_bump_rta_worst").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                            "p_completed_at".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_event_type".to_string(),
                            "p_limit".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_slowest_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_event_type".to_string(),
                            "p_limit".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_combined_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_limit".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_global_combined_slowest_ranking").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_limit".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("get_bump_rta_record_ranks").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_event_type".to_string(),
                            "p_elapsed_ms".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("party_game_record_win").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_guild_id".to_string(),
                            "p_user_id".to_string(),
                            "p_game".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_seed").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_pool".to_string(),
                            "p_treasury".to_string(),
                            "p_total_recycled".to_string(),
                            "p_total_paid".to_string(),
                            "p_total_released".to_string(),
                            "p_total_boosted".to_string(),
                            "p_lottery_boost_pending".to_string(),
                            "p_total_house_paid".to_string(),
                            "p_last_release_date".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_pay_house").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_refund_house").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from([
                            "p_pool_part".to_string(),
                            "p_treasury_part".to_string(),
                        ])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_add_loss").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_pay").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("economy_pool_refund").to_string(),
                    serde_json::to_value(
                        &(std::collections::HashSet::from(["p_amount".to_string()])
                            .iter()
                            .cloned()
                            .collect::<std::collections::HashSet<_>>()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __data_RPC_SCALAR_RESULTS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "transfer_coins".to_string(),
            "party_game_record_win".to_string(),
            "economy_pool_refund_house".to_string(),
            "economy_pool_pay".to_string(),
            "economy_pool_refund".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_FILTER_OPERATORS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "eq".to_string(),
            "neq".to_string(),
            "gt".to_string(),
            "gte".to_string(),
            "lt".to_string(),
            "lte".to_string(),
            "like".to_string(),
            "ilike".to_string(),
            "contains".to_string(),
            "is".to_string(),
            "in".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const MAX_LIMIT: i64 = 10000;

pub const DEFAULT_LIMIT: i64 = 1000;

// UNIMPLEMENTED: class Filter: inheritance from BaseModel is not supported in v1 (api/app.py:67:0)

// UNIMPLEMENTED: class Ordering: inheritance from BaseModel is not supported in v1 (api/app.py:74:0)

// UNIMPLEMENTED: class QueryRequest: inheritance from BaseModel is not supported in v1 (api/app.py:80:0)

// UNIMPLEMENTED: class RPCRequest: inheritance from BaseModel is not supported in v1 (api/app.py:93:0)

pub fn _unauthorized(authorization: Option<String>) {
    let mut expected = {
        let __d = "".to_string();
        std::env::var(&"BOT_API_KEY").unwrap_or(__d)
    };
    let mut provided = {
        let __v = (authorization).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    };
    if (!(!(expected).is_empty())
        || !(provided.starts_with(&"Bearer "))
        || !(__xlate_slice_str(&provided, Some(7 as i64), None, None) == expected))
    {
        __xlate_raise("HTTPException", String::new());
    }
}

pub const _SCHEMA_TTL_SECONDS: f64 = 120.0;

pub fn __global__columns_cache(
) -> &'static std::sync::Mutex<HashMap<String, (f64, HashMap<String, String>)>> {
    static DATA: std::sync::OnceLock<
        std::sync::Mutex<HashMap<String, (f64, HashMap<String, String>)>>,
    > = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __global__primary_key_cache(
) -> &'static std::sync::Mutex<HashMap<String, (f64, Vec<String>)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (f64, Vec<String>)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn _columns(conn: Connection, table: String) -> HashMap<String, String> {
    if !__data_TABLES().contains(&table) {
        __xlate_raise("HTTPException", String::new());
    }
    let mut cached = __global__columns_cache()
        .lock()
        .unwrap()
        .clone()
        .get(&table)
        .cloned();
    if (cached.is_some() && (cached.clone().unwrap()).0 > __xlate_monotonic()) {
        return (cached.clone().unwrap()).1;
    }
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:121:4)
    if !(found) {
        __xlate_raise("HTTPException", String::new());
    }
    {
        let __k = table;
        let __v = (__xlate_monotonic() + _SCHEMA_TTL_SECONDS, found);
        __global__columns_cache().lock().unwrap().insert(__k, __v);
    }
    found
}

pub fn _primary_key(conn: Connection, table: String) -> Vec<String> {
    let mut cached = __global__primary_key_cache()
        .lock()
        .unwrap()
        .clone()
        .get(&table)
        .cloned();
    if (cached.is_some() && (cached.clone().unwrap()).0 > __xlate_monotonic()) {
        return (cached.clone().unwrap()).1;
    }
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:138:4)
    {
        let __k = table;
        let __v = (__xlate_monotonic() + _SCHEMA_TTL_SECONDS, found);
        __global__primary_key_cache()
            .lock()
            .unwrap()
            .insert(__k, __v);
    }
    found
}

pub fn _identifier(name: String, columns: HashMap<String, String>) -> Identifier {
    if !columns.contains_key(&name) {
        __xlate_raise("HTTPException", String::new());
    }
    sql.Identifier(name)
}

pub fn _adapt(value: &Value, column: String, types: HashMap<String, String>) -> Value {
    if __xlate_value_compare(
        "==",
        &{
            let _ = (todo!("UNIMPLEMENTED: `types.get()` has no Rust equivalent"));
            serde_json::Value::Null
        },
        &serde_json::to_value(&("jsonb")).unwrap(),
    ) {
        return Jsonb(value);
    }
    if __xlate_value_compare(
        "==",
        &{
            let _ = (todo!("UNIMPLEMENTED: `types.get()` has no Rust equivalent"));
            serde_json::Value::Null
        },
        &serde_json::to_value(&("json")).unwrap(),
    ) {
        return Json(value);
    }
    (value).clone()
}

pub fn _where(request: QueryRequest, types: HashMap<String, String>) -> (Composable, Vec<Value>) {
    let mut clauses: Vec<Composable> = Vec::<Composable>::new();
    let mut params: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut operators = serde_json::Value::Object(
        vec![
            (("eq").to_string(), serde_json::to_value(&("=")).unwrap()),
            (("neq").to_string(), serde_json::to_value(&("<>")).unwrap()),
            (("gt").to_string(), serde_json::to_value(&(">")).unwrap()),
            (("gte").to_string(), serde_json::to_value(&(">=")).unwrap()),
            (("lt").to_string(), serde_json::to_value(&("<")).unwrap()),
            (("lte").to_string(), serde_json::to_value(&("<=")).unwrap()),
            (
                ("like").to_string(),
                serde_json::to_value(&("LIKE")).unwrap(),
            ),
            (
                ("ilike").to_string(),
                serde_json::to_value(&("ILIKE")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    for item in QueryRequest::__classvar_filters() {
        if !__data_FILTER_OPERATORS().contains(&item.op) {
            __xlate_raise("HTTPException", String::new());
        }
        let mut col = _identifier(item.column, types);
        if item.op.as_str() == "is" {
            let mut value = Filter::__classvar_value();
            let mut normalized = if (value.is_string()) {
                serde_json::to_value(&(value.as_str().unwrap().to_string().to_lowercase())).unwrap()
            } else {
                value
            };
            if __xlate_value_compare(
                "in",
                &normalized,
                &serde_json::to_value(&(((), "null".to_string()))).unwrap(),
            ) {
                clauses.push(sql.SQL("{} IS NULL").format(col));
            } else if __xlate_value_compare(
                "in",
                &normalized,
                &serde_json::to_value(&((true, "true".to_string()))).unwrap(),
            ) {
                clauses.push(sql.SQL("{} IS TRUE").format(col));
            } else if __xlate_value_compare(
                "in",
                &normalized,
                &serde_json::to_value(&((false, "false".to_string()))).unwrap(),
            ) {
                clauses.push(sql.SQL("{} IS FALSE").format(col));
            } else {
                __xlate_raise("HTTPException", String::new());
            }
        } else if (std::collections::HashSet::from(["eq".to_string(), "neq".to_string()])
            .contains(&item.op)
            && __xlate_value_compare("is", &Filter::__classvar_value(), &{
                let _ = (());
                serde_json::Value::Null
            }))
        {
            clauses.push(sql.SQL("{} IS {}NULL").format(
                col,
                if item.op.as_str() == "neq" {
                    sql.SQL("NOT ")
                } else {
                    sql.SQL("")
                },
            ));
        } else if item.op.as_str() == "in" {
            if !({
                let __v = &(Filter::__classvar_value());
                (__v.is_array())
            }) {
                __xlate_raise("HTTPException", String::new());
            }
            if !(__truthy(&(Filter::__classvar_value()))) {
                clauses.push(sql.SQL("FALSE"));
            } else {
                let mut placeholders = sql.SQL(", ").join(
                    {
                        let __v = (Filter::__classvar_value());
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
                    .map(|_| sql.Placeholder()),
                );
                clauses.push(sql.SQL("{} IN ({})").format(col, placeholders));
                params.extend(
                    {
                        let __v = (Filter::__classvar_value());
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
                    .map(|value| _adapt(&(value), item.column, types)),
                );
            }
        } else if item.op.as_str() == "contains" {
            clauses.push(sql.SQL("{} @> %s").format(col));
            params.push(_adapt(&(Filter::__classvar_value()), item.column, types));
        } else {
            clauses.push(
                sql.SQL("{} {} %s").format(
                    col,
                    sql.SQL(
                        (operators)
                            .get(item.op.as_str())
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", item.op.as_str()))
                            })
                            .clone(),
                    ),
                ),
            );
            params.push(_adapt(&(Filter::__classvar_value()), item.column, types));
        }
    }
    if !(!(clauses).is_empty()) {
        return (sql.SQL(""), params);
    }
    (sql.SQL(" WHERE ") + sql.SQL(" AND ").join(clauses), params)
}

pub fn _selected_columns(value: &Value, types: HashMap<String, String>) -> Composable {
    if (__xlate_value_compare(
        "==",
        &(value).clone(),
        &serde_json::to_value(&("*")).unwrap(),
    ) || __xlate_value_compare(
        "==",
        &(value).clone(),
        &serde_json::to_value(&(vec!["*".to_string()])).unwrap(),
    )) {
        return sql.SQL("*");
    }
    let mut names = if (value.is_string()) {
        serde_json::to_value(
            &(value
                .as_str()
                .unwrap()
                .to_string()
                .split(&",")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()),
        )
        .unwrap()
    } else {
        (value).clone()
    };
    names = {
        let __v = (names);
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
    .map(|name| name.strip())
    .collect::<Vec<_>>();
    if (!(names) || names.into_iter().any(|name| !(*name))) {
        __xlate_raise("HTTPException", String::new());
    }
    sql.SQL(", ")
        .join(names.into_iter().map(|name| _identifier(name, types)))
}

pub fn _execute_query(conn: Connection, request: QueryRequest) -> Vec<Value> {
    let mut types = _columns(conn, request.table);
    let mut table = sql.Identifier("public", request.table);
    let (mut r#where, mut params) = _where(request, types);
    let mut action = QueryRequest::__classvar_action();
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:226:4)
}

pub fn _execute_rpc(conn: Connection, request: RPCRequest) -> Value {
    let mut allowed = (__get(&__data_RPC_ARGUMENTS(), &request.name)).clone();
    if __xlate_value_compare("is", &allowed, &{
        let _ = (());
        serde_json::Value::Null
    }) {
        __xlate_raise("HTTPException", String::new());
    }
    if (!(__truthy(&(RPCRequest::__classvar_params())))
        || !({
            let __v = (RPCRequest::__classvar_params());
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
        .cloned()
        .collect::<std::collections::HashSet<_>>()
        .is_subset(&allowed)))
    {
        __xlate_raise("HTTPException", String::new());
    }
    let mut args = RPCRequest::__classvar_params()
        .as_object()
        .unwrap()
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<(String, serde_json::Value)>>()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    let mut named_args = sql
        .SQL(", ")
        .join(args.iter().cloned().filter_map(|__comp_item| {
            let (name, _) = __comp_item.clone();
            Some(sql.SQL("{} => %s").format(sql.Identifier(name)))
        }));
    let mut statement = sql.SQL("SELECT * FROM {}.{}({})").format(
        sql.Identifier("public"),
        sql.Identifier(request.name),
        named_args,
    );
    // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:299:4)
}

// UNIMPLEMENTED: decorator `@asynccontextmanager` is unsupported by default (api/app.py:310:0)
pub async fn lifespan(mut app: FastAPI) {
    let mut dsn = {
        let __d = "".to_string();
        std::env::var(&"DATABASE_URL").unwrap_or(__d)
    }
    .trim()
    .to_string();
    let mut api_key = {
        let __d = "".to_string();
        std::env::var(&"BOT_API_KEY").unwrap_or(__d)
    }
    .trim()
    .to_string();
    if (!(!(dsn).is_empty()) || !(!(api_key).is_empty())) {
        __xlate_raise(
            "RuntimeError",
            format!("{}", "DATABASE_URL and BOT_API_KEY must be configured"),
        );
    }
    let mut pool = ConnectionPool();
    pool.open();
    app.state.pool = pool;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                // UNIMPLEMENTED: expression Yield is not supported in v1 (api/app.py:326:8)
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                __try_pend_2 = Some(__payload);
            }
        }
        pool.close();
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return;
        }
    }
}

pub fn _pool(request: Request) -> ConnectionPool {
    let mut pool = getattr(request.app.state, "pool", ());
    if pool.is_none() {
        __xlate_raise("HTTPException", String::new());
    }
    pool
}

pub fn _database_error(exc: Error) -> HTTPException {
    let mut state = {
        let __v = (getattr(exc, "sqlstate", ())).clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            "DATABASE_ERROR"
        }
    };
    let mut diagnostic = getattr(exc, "diag", ());
    let mut message = {
        let __v = ({
            let _ = &diagnostic;
            ()
        })
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            "Database operation failed"
        }
    };
    __data_log().warning(&format!("Database request failed ({}): {}", state, message));
    HTTPException()
}

// UNIMPLEMENTED: decorator `@app.get("/healthz")` is unsupported by default (api/app.py:351:0)
pub fn healthz(request: Request) -> Value {
    let mut pool = _pool(request);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_4: Option<Value> = None;
        let mut __try_pend_5: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_3 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                // UNIMPLEMENTED: `with` context manager is unsupported (api/app.py:354:8)
                None
            }));
        match __try_res_3 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_4 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                let exc: String = __exc.msg.clone();
                                __data_log().warning(&format!("health check failed: {}", exc));
                                __xlate_raise("HTTPException", String::new());
                                None
                            },
                        ));
                        match __h_res_6 {
                            Ok(__hr) => {
                                __try_ret_4 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_5 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_5 = Some(__payload);
                    }
                } else {
                    __try_pend_5 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_5 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_4 {
            return __v;
        }
    }
    serde_json::Value::Object(
        vec![(
            ("status").to_string(),
            serde_json::to_value(&("ok")).unwrap(),
        )]
        .into_iter()
        .collect(),
    )
}

// UNIMPLEMENTED: decorator `@app.post("/v1/query")` is unsupported by default (api/app.py:363:0)
pub fn query(request: Request, body: QueryRequest, authorization: Option<String>) -> Value {
    _unauthorized(authorization);
    let mut pool = _pool(request);
    // UNIMPLEMENTED: except handler for unmodeled exception `HTTPException` is unsupported (inheritance hierarchy cannot be verified statically) (api/app.py:366:4)
    unreachable!();
}

// UNIMPLEMENTED: decorator `@app.post("/v1/rpc")` is unsupported by default (api/app.py:379:0)
pub fn rpc(request: Request, body: RPCRequest, authorization: Option<String>) -> Value {
    _unauthorized(authorization);
    let mut pool = _pool(request);
    // UNIMPLEMENTED: except handler for unmodeled exception `HTTPException` is unsupported (inheritance hierarchy cannot be verified statically) (api/app.py:382:4)
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut app = FastAPI();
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
