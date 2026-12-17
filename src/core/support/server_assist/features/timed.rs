//! Scheduled announcements and one-shot reminders posted by the server-assist hub.

use std::collections::HashMap;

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
            if __n.is_f64() { "float" } else { "int" }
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "division by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "integer modulo by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ValueError",
                        "negative shift count".to_string(),
                    );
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
                return __xlate_value_from_int(if __op == "<<" {
                    __x << __y
                } else {
                    __x >> __y
                });
            }
            "&" => return __xlate_value_from_int(__x & __y),
            "|" => return __xlate_value_from_int(__x | __y),
            "^" => return __xlate_value_from_int(__x ^ __y),
            _ => {}
        }
    }
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
        match __op {
            "+" => return __xlate_value_from_float(__x + __y),
            "-" => return __xlate_value_from_float(__x - __y),
            "*" => return __xlate_value_from_float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float division by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float modulo".to_string(),
                    );
                }
                let __r = __x % __y;
                return __xlate_value_from_float(
                    if __r != 0.0 && ((__r < 0.0) != (__y < 0.0)) {
                        __r + __y
                    } else {
                        __r
                    },
                );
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
                        "negative number cannot be raised to a fractional power"
                            .to_string(),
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
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
        if let (Some(__i), Some(__j)) = (
            __xlate_value_as_int(__a),
            __xlate_value_as_int(__b),
        ) {
            return __i == __j;
        }
        return __x == __y;
    }
    match (__a, __b) {
        (V::Null, V::Null) => true,
        (V::String(__x), V::String(__y)) => __x == __y,
        (V::Array(__x), V::Array(__y)) => {
            __x.len() == __y.len()
                && __x.iter().zip(__y.iter()).all(|(__u, __v)| __xlate_value_eq(__u, __v))
        }
        (V::Object(__x), V::Object(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.get(__k).is_some_and(|__w| __xlate_value_eq(__v, __w))
                })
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
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_int(__a),
        __xlate_value_as_int(__b),
    ) {
        return Some(__x.cmp(&__y));
    }
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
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
fn __xlate_value_compare(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> bool {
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
                V::Array(__xs) => {
                    __xs.iter().any(|__x| __xlate_value_eq(__a, __x))
                }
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
            V::Array(_) => __xlate_raise(
                "TypeError",
                "unhashable type: 'list'".to_string(),
            ),
            V::Object(_) => __xlate_raise(
                "TypeError",
                "unhashable type: 'dict'".to_string(),
            ),
            _ => {
                // JSON object keys are strings; a non-string
                // key cannot be present.
                __xlate_raise(
                    "KeyError",
                    match __key {
                        V::Null => "None".to_string(),
                        V::Bool(__b) => {
                            if *__b { "True" } else { "False" }.to_string()
                        }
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
        V::Bool(__b) => {
            __xlate_pyformat_i64(if *__b { 1 } else { 0 }, __spec)
        }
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
                __xlate_raise(
                    "ValueError",
                    "Cannot specify ',' with 's'.".to_string(),
                );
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
            __xlate_raise(
                "ValueError",
                "incomplete format".to_string(),
            );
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
        if !matches!(__ty, 's' | 'r' | 'd' | 'i' | 'u' | 'f' | 'F' | 'g' | 'G' | 'e' | 'E' | 'x' | 'X' | 'o' | 'c' | 'a') {
            __xlate_raise(
                "ValueError",
                format!(
                    "unsupported format character '{}' (0x{:x}) at index {}",
                    __ty, __ty as u32, __start + 1
                ),
            );
        }
        let __val: V = if let Some(__k) = &__key {
            match __arg {
                V::Object(__o) => match __o.get(__k) {
                    Some(__v) => __v.clone(),
                    None => __xlate_raise("KeyError", format!("'{}'", __k)),
                },
                _ => __xlate_raise(
                    "TypeError",
                    "format requires a mapping".to_string(),
                ),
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
                let __spec = format!(
                    "{}{}{}",
                    if __align_left { "<" } else { ">" },
                    __width,
                    ""
                );
                __xlate_pyformat_str(&__text, &__spec)
            }
            'c' => {
                let __ch = match &__val {
                    V::String(__s) if __s.chars().count() == 1 => {
                        __s.chars().next().unwrap()
                    }
                    _ => match __xlate_value_as_int(&__val) {
                        Some(__n) => char::from_u32(__n as u32).unwrap_or('\u{fffd}'),
                        None => __xlate_raise(
                            "TypeError",
                            "%c requires int or char".to_string(),
                        ),
                    },
                };
                let __spec = format!(
                    "{}{}",
                    if __align_left { "<" } else { ">" },
                    __width
                );
                __xlate_pyformat_str(&__ch.to_string(), &__spec)
            }
            'd' | 'i' | 'u' => {
                let Some(__n) = __xlate_value_as_int(&__val).or_else(|| {
                    __xlate_value_as_float(&__val).map(|__f| __f as i128)
                }) else {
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
            __xs
                .iter()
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

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(__f: F) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
}
fn __xlate_slice_indices(__len: i64, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 { __xlate_raise("ValueError", "slice step cannot be zero".to_string()); }
    let (__lower, __upper) = if __step > 0 { (0i64, __len) } else { (-1i64, __len - 1) };
    let mut __start = match __lo { None => if __step > 0 { __lower } else { __upper }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let __stop = match __hi { None => if __step > 0 { __upper } else { __lower }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let mut __out = Vec::new();
    if __step > 0 { while __start < __stop { __out.push(__start as usize); __start += __step; } } else { while __start > __stop { __out.push(__start as usize); __start += __step; } }
    __out
}
fn __xlate_slice_vec<T: Clone>(__xs: &[T], __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __xs[__i].clone()).collect()
}
fn __xlate_slice_str(__s: impl AsRef<str>, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __chars[__i]).collect()
}
fn __xlate_slice_value(__v: &serde_json::Value, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> serde_json::Value {
    match __v {
        serde_json::Value::Array(__a) => serde_json::Value::Array(__xlate_slice_indices(__a.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __a[__i].clone()).collect()),
        serde_json::Value::String(__s) => serde_json::Value::String(__xlate_slice_str(__s, __lo, __hi, __step)),
        _ => __xlate_raise("TypeError", "value is not subscriptable with a slice".to_string()),
    }
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() { "-inf".to_string() } else { "inf".to_string() };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateColor { pub value: i64 }
impl __XlateColor {
    fn new(value: i64) -> Self { Self { value } }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self { Self { value: (r << 16) + (g << 8) + b } }
    fn teal() -> Self { Self::new(0x1abc9c) }
    fn dark_teal() -> Self { Self::new(0x11806a) }
    fn green() -> Self { Self::new(0x2ecc71) }
    fn dark_green() -> Self { Self::new(0x1f8b4c) }
    fn blue() -> Self { Self::new(0x3498db) }
    fn dark_blue() -> Self { Self::new(0x206694) }
    fn purple() -> Self { Self::new(0x9b59b6) }
    fn dark_purple() -> Self { Self::new(0x71368a) }
    fn magenta() -> Self { Self::new(0xe91e63) }
    fn dark_magenta() -> Self { Self::new(0xad1457) }
    fn gold() -> Self { Self::new(0xf1c40f) }
    fn dark_gold() -> Self { Self::new(0xc27c0e) }
    fn orange() -> Self { Self::new(0xe67e22) }
    fn dark_orange() -> Self { Self::new(0xa84300) }
    fn red() -> Self { Self::new(0xe74c3c) }
    fn dark_red() -> Self { Self::new(0x992d22) }
    fn lighter_grey() -> Self { Self::new(0x95a5a6) }
    fn dark_grey() -> Self { Self::new(0x607d8b) }
    fn light_grey() -> Self { Self::new(0x979c9f) }
    fn darker_grey() -> Self { Self::new(0x546e7a) }
    fn og_blurple() -> Self { Self::new(0x7289da) }
    fn blurple() -> Self { Self::new(0x5865f2) }
    fn greyple() -> Self { Self::new(0x99aab5) }
    fn dark_theme() -> Self { Self::new(0x1a1a1e) }
    fn fuchsia() -> Self { Self::new(0xeb459e) }
    fn yellow() -> Self { Self::new(0xfee75c) }
    fn brand_green() -> Self { Self::new(0x57f287) }
    fn brand_red() -> Self { Self::new(0xed4245) }
    fn pink() -> Self { Self::new(0xeb459e) }
    fn default() -> Self { Self::new(0) }
    fn random() -> Self { Self::new(0) }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "#{:06x}", self.value) }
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
    fn new(title: Option<String>, description: Option<String>, url: Option<String>, color: Option<i64>, timestamp: Option<String>) -> Self {
        Self { title, description, url, color, timestamp, footer: None, image: None, thumbnail: None, author: None, fields: Vec::new() }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields.push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index).max(0) as usize } else { (index as usize).min(self.fields.len()) };
        self.fields.insert(i, serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index) as usize } else { index as usize };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index) as usize } else { index as usize };
        if i < self.fields.len() { self.fields.remove(i); }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self { self.fields.clear(); self.clone() }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text { m.insert("text".to_string(), serde_json::Value::String(t)); }
        if let Some(u) = icon_url { m.insert("icon_url".to_string(), serde_json::Value::String(u)); }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self { self.image = Some(serde_json::json!({ "url": url })); self.clone() }
    fn set_thumbnail(&mut self, url: String) -> Self { self.thumbnail = Some(serde_json::json!({ "url": url })); self.clone() }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url { m.insert("url".to_string(), serde_json::Value::String(u)); }
        if let Some(u) = icon_url { m.insert("icon_url".to_string(), serde_json::Value::String(u)); }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer { m.insert("footer".to_string(), v.clone()); }
        if let Some(v) = &self.image { m.insert("image".to_string(), v.clone()); }
        if let Some(v) = &self.thumbnail { m.insert("thumbnail".to_string(), v.clone()); }
        if let Some(v) = &self.author { m.insert("author".to_string(), v.clone()); }
        if !self.fields.is_empty() { m.insert("fields".to_string(), serde_json::Value::Array(self.fields.clone())); }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color { m.insert("color".to_string(), serde_json::json!(c)); }
        if let Some(t) = &self.timestamp { m.insert("timestamp".to_string(), serde_json::Value::String(t.clone())); }
        m.insert("type".to_string(), serde_json::Value::String("rich".to_string()));
        if let Some(d) = &self.description { if !d.is_empty() { m.insert("description".to_string(), serde_json::Value::String(d.clone())); } }
        if let Some(u) = &self.url { if !u.is_empty() { m.insert("url".to_string(), serde_json::Value::String(u.clone())); } }
        if let Some(t) = &self.title { if !t.is_empty() { m.insert("title".to_string(), serde_json::Value::String(t.clone())); } }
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
    fn new(label: String, value: String, description: Option<String>, emoji: Option<serde_json::Value>, default: bool) -> Self {
        Self { label, value, description, emoji, default }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert("label".to_string(), serde_json::Value::String(self.label.clone()));
        m.insert("value".to_string(), serde_json::Value::String(self.value.clone()));
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description { m.insert("description".to_string(), serde_json::Value::String(d.clone())); }
        if let Some(e) = &self.emoji { m.insert("emoji".to_string(), e.clone()); }
        serde_json::Value::Object(m)
    }
}

macro_rules! __xlate_flag_type {
    ($name:ident, $kind:literal, $(($flag:literal, $bit:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
        struct $name { value: i64 }
        impl $name {
            fn new(value: i64) -> Self { Self { value } }
            fn from_flags(__flags: Vec<(&str, bool)>) -> Self {
                let mut __v: i64 = 0;
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { __v |= __bit; } else { __v &= !__bit; }
                }
                Self { value: __v }
            }
            fn with_flags(mut self, __flags: Vec<(&str, bool)>) -> Self {
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { self.value |= __bit; } else { self.value &= !__bit; }
                }
                self
            }
            fn get_value(&self) -> i64 { self.value }
            fn get_flag(&self, __n: &str) -> bool {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                self.value & __bit == __bit
            }
            fn set_flag(&mut self, __n: &str, __on: bool) {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                if __on { self.value |= __bit; } else { self.value &= !__bit; }
            }
            fn flag_items(&self) -> Vec<(String, bool)> {
                vec![$(( $flag.to_string(), self.value & ($bit as i64) == ($bit as i64) )),+]
            }
            fn is_truthy(&self) -> bool { self.value != 0 }
        }
        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, __o: Self) -> Self { Self { value: self.value | __o.value } }
        }
        impl std::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, __o: Self) -> Self { Self { value: self.value & __o.value } }
        }
        impl std::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, __o: Self) -> Self { Self { value: self.value ^ __o.value } }
        }
        impl std::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self { Self { value: !self.value } }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(__f, "<{} value={}>", stringify!($name).trim_start_matches("__Xlate"), self.value)
            }
        }
    };
}
__xlate_flag_type!(__XlatePermissions, "permission",
    ("create_instant_invite", 1), ("kick_members", 2), ("ban_members", 4),
    ("administrator", 8), ("manage_channels", 16), ("manage_guild", 32),
    ("add_reactions", 64), ("view_audit_log", 128), ("priority_speaker", 256),
    ("stream", 512), ("read_messages", 1024), ("view_channel", 1024),
    ("send_messages", 2048), ("send_tts_messages", 4096), ("manage_messages", 8192),
    ("embed_links", 16384), ("attach_files", 32768), ("read_message_history", 65536),
    ("mention_everyone", 131072), ("external_emojis", 262144),
    ("use_external_emojis", 262144), ("view_guild_insights", 524288),
    ("connect", 1048576), ("speak", 2097152), ("mute_members", 4194304),
    ("deafen_members", 8388608), ("move_members", 16777216),
    ("use_voice_activation", 33554432), ("change_nickname", 67108864),
    ("manage_nicknames", 134217728), ("manage_roles", 268435456),
    ("manage_permissions", 268435456), ("manage_webhooks", 536870912),
    ("manage_expressions", 1073741824), ("manage_emojis", 1073741824),
    ("manage_emojis_and_stickers", 1073741824), ("use_application_commands", 2147483648),
    ("request_to_speak", 4294967296), ("manage_events", 8589934592),
    ("manage_threads", 17179869184), ("create_public_threads", 34359738368),
    ("create_private_threads", 68719476736), ("external_stickers", 137438953472),
    ("use_external_stickers", 137438953472), ("send_messages_in_threads", 274877906944),
    ("use_embedded_activities", 549755813888), ("moderate_members", 1099511627776),
    ("view_creator_monetization_analytics", 2199023255552),
    ("use_soundboard", 4398046511104), ("create_expressions", 8796093022208),
    ("create_events", 17592186044416), ("use_external_sounds", 35184372088832),
    ("send_voice_messages", 70368744177664), ("set_voice_channel_status", 281474976710656),
    ("send_polls", 562949953421312), ("create_polls", 562949953421312),
    ("use_external_apps", 1125899906842624), ("pin_messages", 2251799813685248),
    ("bypass_slowmode", 4503599627370496));
impl __XlatePermissions {
    fn all() -> Self { Self::new(8866461766385663) }
    fn none() -> Self { Self::new(0) }
    fn general() -> Self { Self::new(10996995851440) }
    fn membership() -> Self { Self::new(1099712954375) }
    fn text() -> Self { Self::new(8515152769448000) }
    fn voice() -> Self { Self::new(321607217185536) }
    fn stage() -> Self { Self::new(4294967296) }
    fn stage_moderator() -> Self { Self::new(20971536) }
    fn elevated() -> Self { Self::new(1118570553406) }
    fn apps() -> Self { Self::new(1126451810140160) }
    fn events() -> Self { Self::new(17600775979008) }
    fn advanced() -> Self { Self::new(8) }
    fn all_channel() -> Self { Self::new(8555290110197585) }
    fn is_subset(&self, __o: Self) -> bool { self.value & __o.value == self.value }
    fn is_superset(&self, __o: Self) -> bool { self.value & __o.value == __o.value }
    fn is_strict_subset(&self, __o: Self) -> bool { self.is_subset(__o) && self.value != __o.value }
    fn is_strict_superset(&self, __o: Self) -> bool { self.is_superset(__o) && self.value != __o.value }
    fn update(&mut self, __flags: Vec<(&str, bool)>) { *self = self.with_flags(__flags); }
    fn handle_overwrite(&mut self, __allow: i64, __deny: i64) {
        self.value = (self.value & !__deny) | __allow;
    }
}
__xlate_flag_type!(__XlateIntents, "flag",
    ("guilds", 1), ("members", 2), ("moderation", 4), ("bans", 4),
    ("emojis", 8), ("emojis_and_stickers", 8), ("expressions", 8),
    ("integrations", 16), ("webhooks", 32), ("invites", 64),
    ("voice_states", 128), ("presences", 256), ("messages", 4608),
    ("guild_messages", 512), ("dm_messages", 4096), ("reactions", 9216),
    ("guild_reactions", 1024), ("dm_reactions", 8192), ("typing", 18432),
    ("guild_typing", 2048), ("dm_typing", 16384), ("message_content", 32768),
    ("guild_scheduled_events", 65536), ("auto_moderation", 3145728),
    ("auto_moderation_configuration", 1048576), ("auto_moderation_execution", 2097152),
    ("polls", 50331648), ("guild_polls", 16777216), ("dm_polls", 33554432));
impl __XlateIntents {
    fn all() -> Self { Self::new(53608447) }
    fn default_intents() -> Self { Self::new(53575421) }
    fn none() -> Self { Self::new(0) }
}
__xlate_flag_type!(__XlateMessageFlags, "flag",
    ("crossposted", 1), ("is_crossposted", 2), ("suppress_embeds", 4),
    ("source_message_deleted", 8), ("urgent", 16), ("has_thread", 32),
    ("ephemeral", 64), ("loading", 128), ("failed_to_mention_some_roles_in_thread", 256),
    ("suppress_notifications", 4096), ("silent", 4096), ("voice", 8192),
    ("forwarded", 16384), ("components_v2", 32768));
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
struct __XlatePermissionOverwrite { allow: i64, deny: i64 }
impl __XlatePermissionOverwrite {
    fn new() -> Self { Self { allow: 0, deny: 0 } }
    fn from_flags(__flags: Vec<(&str, Option<bool>)>) -> Self {
        let mut __s = Self::new();
        __s.update(__flags);
        __s
    }
    fn from_pair(__allow: __XlatePermissions, __deny: __XlatePermissions) -> Self {
        Self { allow: __allow.value, deny: __deny.value }
    }
    fn pair(&self) -> (__XlatePermissions, __XlatePermissions) {
        (__XlatePermissions::new(self.allow), __XlatePermissions::new(self.deny))
    }
    fn is_empty(&self) -> bool { self.allow == 0 && self.deny == 0 }
    fn get_flag(&self, __n: &str) -> Option<bool> {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        if self.allow & __bit != 0 { Some(true) }
        else if self.deny & __bit != 0 { Some(false) }
        else { None }
    }
    fn set_flag(&mut self, __n: &str, __v: Option<bool>) {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        match __v {
            Some(true) => { self.allow |= __bit; self.deny &= !__bit; }
            Some(false) => { self.deny |= __bit; self.allow &= !__bit; }
            None => { self.allow &= !__bit; self.deny &= !__bit; }
        }
    }
    fn update(&mut self, __flags: Vec<(&str, Option<bool>)>) {
        for (__n, __v) in __flags {
            // PermissionOverwrite raises ValueError for unknown names.
            if __XlatePermissions::new(0).flag_items().iter().all(|(__f, _)| __f != __n) {
                __xlate_raise("ValueError", format!("no permission called {}.", __n));
            }
            self.set_flag(__n, __v);
        }
    }
}
impl std::fmt::Display for __XlatePermissionOverwrite {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<PermissionOverwrite allow={} deny={}>", self.allow, self.deny)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
struct __XlateDiscordObject { id: i64 }
impl __XlateDiscordObject {
    fn new(id: i64) -> Self { Self { id } }
    fn get_id(&self) -> i64 { self.id }
}
impl std::fmt::Display for __XlateDiscordObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Object id={} type=<class 'discord.object.Object'>>", self.id)
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
enum __XlateMentionSet { Default, All, None_, Ids(Vec<i64>) }
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct __XlateAllowedMentions {
    everyone: Option<bool>,
    users: __XlateMentionSet,
    roles: __XlateMentionSet,
    replied_user: Option<bool>,
}
impl __XlateAllowedMentions {
    fn new(everyone: Option<bool>, users: __XlateMentionSet, roles: __XlateMentionSet, replied_user: Option<bool>) -> Self {
        Self { everyone, users, roles, replied_user }
    }
    fn all() -> Self {
        Self::new(Some(true), __XlateMentionSet::All, __XlateMentionSet::All, Some(true))
    }
    fn none() -> Self {
        Self::new(Some(false), __XlateMentionSet::None_, __XlateMentionSet::None_, Some(false))
    }
    fn get_everyone(&self) -> bool { self.everyone.unwrap_or(true) }
    fn get_replied_user(&self) -> bool { self.replied_user.unwrap_or(true) }
    fn merge(&self, __o: Self) -> Self {
        Self {
            everyone: if __o.everyone.is_none() { self.everyone } else { __o.everyone },
            users: if __o.users == __XlateMentionSet::Default { self.users.clone() } else { __o.users },
            roles: if __o.roles == __XlateMentionSet::Default { self.roles.clone() } else { __o.roles },
            replied_user: if __o.replied_user.is_none() { self.replied_user } else { __o.replied_user },
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __parse: Vec<serde_json::Value> = Vec::new();
        let mut __m = serde_json::Map::new();
        if self.get_everyone() { __parse.push(serde_json::json!("everyone")); }
        match &self.users {
            __XlateMentionSet::Default | __XlateMentionSet::All => __parse.push(serde_json::json!("users")),
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert("users".to_string(), serde_json::Value::Array(__ids.iter().map(|__i| serde_json::json!(__i)).collect()));
            }
        }
        match &self.roles {
            __XlateMentionSet::Default | __XlateMentionSet::All => __parse.push(serde_json::json!("roles")),
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert("roles".to_string(), serde_json::Value::Array(__ids.iter().map(|__i| serde_json::json!(__i)).collect()));
            }
        }
        if self.get_replied_user() {
            __m.insert("replied_user".to_string(), serde_json::json!(true));
        }
        __m.insert("parse".to_string(), serde_json::Value::Array(__parse));
        serde_json::Value::Object(__m)
    }
}
impl std::fmt::Display for __XlateAllowedMentions {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "AllowedMentions(everyone={}, replied_user={})", self.get_everyone(), self.get_replied_user())
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct __XlateDiscordFile {
    data: Vec<u8>,
    filename: String,
    spoiler: bool,
    description: Option<String>,
    original_pos: usize,
}
impl __XlateDiscordFile {
    fn __finish(__data: Vec<u8>, __filename: Option<String>, __default_name: String, __spoiler: Option<bool>, __description: Option<String>, __pos: usize) -> Self {
        let __name = __filename.unwrap_or(__default_name);
        let mut __stripped = __name.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") { __stripped = __rest; }
        let __filename_spoiler = __stripped != __name;
        Self {
            data: __data,
            filename: __stripped.to_string(),
            spoiler: __spoiler.unwrap_or(__filename_spoiler),
            description: __description,
            original_pos: __pos,
        }
    }
    fn from_bytesio(__fp: __XlateBytesIO, __filename: Option<String>, __spoiler: Option<bool>, __description: Option<String>) -> Self {
        let __pos = __fp.pos;
        Self::__finish(__fp.buf, __filename, "untitled".to_string(), __spoiler, __description, __pos)
    }
    fn from_path(__path: String, __filename: Option<String>, __spoiler: Option<bool>, __description: Option<String>) -> Self {
        let __data = match std::fs::read(&__path) {
            Ok(__d) => __d,
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {
                __xlate_raise("FileNotFoundError", format!("[Errno 2] No such file or directory: '{}'", __path))
            }
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        };
        let __default = __path.rsplit('/').next().unwrap_or(&__path).to_string();
        Self::__finish(__data, __filename, __default, __spoiler, __description, 0)
    }
    fn get_filename(&self) -> String {
        if self.spoiler { format!("SPOILER_{}", self.filename) } else { self.filename.clone() }
    }
    fn set_filename(&mut self, __v: String) {
        let mut __stripped = __v.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") { __stripped = __rest; }
        self.spoiler = __stripped != __v;
        self.filename = __stripped.to_string();
    }
    fn get_uri(&self) -> String { format!("attachment://{}", self.get_filename()) }
    fn get_spoiler(&self) -> bool { self.spoiler }
    fn get_description(&self) -> Option<String> { self.description.clone() }
    fn to_dict(&self, __index: i64) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(__index));
        __m.insert("filename".to_string(), serde_json::json!(self.get_filename()));
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::json!(__d));
        }
        serde_json::Value::Object(__m)
    }
    fn reset(&mut self) {}
    fn close(&mut self) {}
}
impl std::fmt::Display for __XlateDiscordFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<File filename={:?}>", self.get_filename())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
struct __XlateClientTimeout {
    total: Option<f64>,
    connect: Option<f64>,
    sock_read: Option<f64>,
    sock_connect: Option<f64>,
    ceil_threshold: f64,
}
impl __XlateClientTimeout {
    fn new(total: Option<f64>, connect: Option<f64>, sock_read: Option<f64>, sock_connect: Option<f64>, ceil_threshold: f64) -> Self {
        Self { total, connect, sock_read, sock_connect, ceil_threshold }
    }
    fn get_total(&self) -> Option<f64> { self.total }
    fn get_connect(&self) -> Option<f64> { self.connect }
    fn get_sock_read(&self) -> Option<f64> { self.sock_read }
    fn get_sock_connect(&self) -> Option<f64> { self.sock_connect }
    fn get_ceil_threshold(&self) -> f64 { self.ceil_threshold }
}
impl std::fmt::Display for __XlateClientTimeout {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ClientTimeout(total={:?}, connect={:?}, sock_read={:?}, sock_connect={:?}, ceil_threshold={:?})",
            self.total, self.connect, self.sock_read, self.sock_connect, self.ceil_threshold)
    }
}

#[derive(Clone, Debug)]
struct __XlateLogger { name: String }
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> = std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> = std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures().lock().unwrap().push(__XlateLogCapture { target: __target, level: __level, records: Vec::new() });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures().lock().unwrap().pop().map(|__c| __c.records).unwrap_or_default()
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
    fn new(name: impl AsRef<str>) -> Self { Self { name: name.as_ref().to_string() } }
    fn set_level(&self, level: i64) { __xlate_logger_levels().lock().unwrap().insert(self.name.clone(), level); }
    fn eff_level(&self) -> i64 { *__xlate_logger_levels().lock().unwrap().get(&self.name).unwrap_or(&30) }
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
                        __cap.records.push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() { eprintln!("{}", msg.as_ref()); }
    }
    fn debug(&self, msg: impl AsRef<str>) { self.emit(10, msg); }
    fn info(&self, msg: impl AsRef<str>) { self.emit(20, msg); }
    fn warning(&self, msg: impl AsRef<str>) { self.emit(30, msg); }
    fn error(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
    fn critical(&self, msg: impl AsRef<str>) { self.emit(50, msg); }
    fn exception(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
}
#[derive(Clone, Debug, Default)]
struct __XlateStringIO { buf: Vec<char>, pos: usize }
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self { Self { buf: init.as_ref().chars().collect(), pos: 0 } }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, '\0'); }
        for ch in &chars {
            if self.pos < self.buf.len() { self.buf[self.pos] = *ch; } else { self.buf.push(*ch); }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String { self.buf.iter().collect() }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() { return String::new(); }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return String::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO { buf: Vec<u8>, pos: usize }
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self { Self { buf: init, pos: 0 } }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, 0u8); }
        for &byte in b {
            if self.pos < self.buf.len() { self.buf[self.pos] = byte; } else { self.buf.push(byte); }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> { self.buf.clone() }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() { return Vec::new(); }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return Vec::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateTimedelta { pub total_us: i128 }
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self { total_us: (days as i128) * 86_400_000_000 + (seconds as i128) * 1_000_000 + (microseconds as i128) }
    }
    pub fn from_parts(days: i64, seconds: i64, microseconds: i64, milliseconds: i64, minutes: i64, hours: i64, weeks: i64) -> Self {
        Self { total_us: (weeks as i128) * 604_800_000_000 + (days as i128) * 86_400_000_000 + (hours as i128) * 3_600_000_000 + (minutes as i128) * 60_000_000 + (seconds as i128) * 1_000_000 + (milliseconds as i128) * 1_000 + (microseconds as i128) }
    }
    pub fn from_parts_f64(days: f64, seconds: f64, microseconds: f64, milliseconds: f64, minutes: f64, hours: f64, weeks: f64) -> Self {
        let total_us = weeks * 604_800_000_000.0 + days * 86_400_000_000.0 + hours * 3_600_000_000.0 + minutes * 60_000_000.0 + seconds * 1_000_000.0 + milliseconds * 1_000.0 + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 { __xlate_raise("OverflowError", "days=999999999; seconds=0; microseconds=0".to_string()); }
        Self { total_us: total_us.round_ties_even() as i128 }
    }
    pub fn total_seconds(&self) -> f64 { (self.total_us as f64) / 1_000_000.0 }
    pub fn days(&self) -> i64 { self.total_us.div_euclid(86_400_000_000) as i64 }
    pub fn seconds(&self) -> i64 { (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64 }
    pub fn microseconds(&self) -> i64 { (self.total_us.rem_euclid(1_000_000)) as i64 }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self { Self { total_us: self.total_us + rhs.total_us } }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self { Self { total_us: self.total_us - rhs.total_us } }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self { Self { total_us: -self.total_us } }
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
            if us != 0 { write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us) }
            else { write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss) }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDate { pub year: i64, pub month: i64, pub day: i64 }
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 { __xlate_raise("ValueError", "date out of range".to_string()); }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month { 1|3|5|7|8|10|12 => 31, 4|6|9|11 => 30, 2 => if leap { 29 } else { 28 }, _ => 0 };
        if day < 1 || day > dim { __xlate_raise("ValueError", "day is out of range for month".to_string()); }
        Self { year, month, day }
    }
    pub fn isoformat(&self) -> String { format!("{:04}-{:02}-{:02}", self.year, self.month, self.day) }
    pub fn strftime(&self, fmt: &str) -> String { __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt) }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 { __xlate_raise("OverflowError", "date value out of range".to_string()); }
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
        Self { year: y, month: m, day: d }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta { __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0) }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() + rhs.days()) }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() - rhs.days()) }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct __XlateTimezone { pub offset_min: i64 }
impl __XlateTimezone {
    pub fn utc() -> Self { Self { offset_min: 0 } }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, microsecond: i64, tz: Option<__XlateTimezone>) -> Self {
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) || !(0..1_000_000).contains(&microsecond) {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn isoformat(&self) -> String {
        let base = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second);
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else { base };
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

            "milliseconds" => format!("{:02}:{:02}:{:02}.{:03}", self.hour, self.minute, self.second, self.microsecond / 1000),

            "microseconds" => format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond),

            "auto" => {

                if self.microsecond != 0 {

                    format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond)

                } else {

                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)

                }

            }

            _ => __xlate_raise("ValueError", format!("Unknown timespec value: {}", timespec)),

        };

        let base = format!("{:04}-{:02}-{:02}{}{}", self.date.year, self.date.month, self.date.day, sep, time);

        match self.offset_min {

            Some(off) => {

                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)

            }

            None => base,

        }

    }

    pub fn date(&self) -> __XlateDate { self.date }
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
        Self { date, hour, minute, second, microsecond, offset_min: tz.map(|t| t.offset_min) }
    }
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
        let bad = || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 { bad(); }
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
                    let om: i64 = if parts.len() > 1 { parts[1].parse().unwrap_or_else(|_| bad()) } else { 0 };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 { bad(); }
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
                    while f.len() < 6 { f.push('0'); }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond, offset_min,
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
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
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
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self + rhs }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self - rhs }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta { *self - rhs }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { self - *rhs }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { *self - *rhs }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
}
fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') { 1 } else { 0 };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right { __s.rfind(__sep) } else { __s.find(__sep) };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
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
    let __ty = if __i < __chars.len() { Some(__chars[__i]) } else { None };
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
        let __sign_len = if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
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
            let __sign_len = if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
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
            format!("{}%", __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp))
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
                        __raw.trim_end_matches('0').trim_end_matches('.').to_string()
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
        'c' => char::from_u32(__a as u32).map(|__c| __c.to_string()).unwrap_or_default(),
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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    named: std::collections::HashMap<String, String>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn group_name(&self, __name: &str) -> Option<String> {
        self.named.get(__name).cloned()
    }
    fn groupdict(&self) -> std::collections::HashMap<String, String> {
        self.named.clone()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated)
                .unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        Some(self.__build_match(__text, &__caps))
    }
    fn __build_match(&self, __text: &str, __caps: &regex::Captures) -> __XlateMatch {
        let __whole = __caps.get(0).unwrap();
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        let mut __named = std::collections::HashMap::new();
        for __opt_name in self.re.capture_names() {
            if let Some(__name) = __opt_name {
                if let Some(__m) = __caps.name(__name) {
                    __named.insert(__name.to_string(), __m.as_str().to_string());
                }
            }
        }
        __XlateMatch {
            groups: __groups,
            named: __named,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        }
    }
    fn finditer(&self, __text: &str) -> Vec<__XlateMatch> {
        self.re
            .captures_iter(__text)
            .map(|__c| self.__build_match(__text, &__c))
            .collect()
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re.replace_all(__text, __translated.as_str()).into_owned()
    }
    fn sub_n(&self, __repl: &str, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub(__repl, __text);
        }
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re.replacen(__text, __count as usize, __translated.as_str()).into_owned()
    }
    fn sub_fn<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str) -> String {
        self.re
            .replace_all(__text, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
            .into_owned()
    }
    fn sub_fn_n<F: FnMut(&__XlateMatch) -> String>(&self, mut __f: F, __text: &str, __count: i64) -> String {
        if __count <= 0 {
            return self.sub_fn(__f, __text);
        }
        self.re
            .replacen(__text, __count as usize, |__caps: &regex::Captures| {
                let __m = self.__build_match(__text, __caps);
                __f(&__m)
            })
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
        0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
        0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
        0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
        0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
        0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
        0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
        0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
        0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
        0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
        0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
        0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
        0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
        0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}


// ===== discord.py UI runtime (2.7.1 payload semantics) =====
pub fn __xlate_discord_auto_id() -> String {
    use std::io::Read;
    let mut __b = [0u8; 16];
    let __ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut __f| __f.read_exact(&mut __b))
        .is_ok();
    if !__ok {
        let __ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|__d| __d.as_nanos())
            .unwrap_or(0);
        __b[..16].copy_from_slice(&__ns.to_le_bytes());
    }
    __b.iter().map(|__x| format!("{:02x}", __x)).collect()
}
pub fn __xlate_discord_check_row(__row: Option<i64>) {
    if let Some(__r) = __row {
        if !(0..5).contains(&__r) {
            __xlate_raise(
                "ValueError",
                "row cannot be negative or greater than or equal to 5".to_string(),
            );
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlatePartialEmoji {
    name: String,
    id: Option<i64>,
    animated: bool,
}
#[allow(dead_code)]
impl __XlatePartialEmoji {
    pub fn new(name: String, animated: bool, id: Option<i64>) -> Self {
        Self { name, id, animated }
    }
    pub fn from_str(__s: String) -> Self {
        // PartialEmoji.from_str does not parse <:name:id> in 2.7.1;
        // the whole string becomes the name (oracle-measured).
        Self { name: __s, id: None, animated: false }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert(
            "id".to_string(),
            match self.id {
                Some(__i) => serde_json::json!(__i),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("name".to_string(), serde_json::Value::String(self.name.clone()));
        if self.animated {
            __m.insert("animated".to_string(), serde_json::json!(true));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_name(&self) -> String { self.name.clone() }
    pub fn set_name(&mut self, __v: String) { self.name = __v; }
    pub fn get_id(&self) -> Option<i64> { self.id }
    pub fn set_id(&mut self, __v: Option<i64>) { self.id = __v; }
    pub fn get_animated(&self) -> bool { self.animated }
    pub fn set_animated(&mut self, __v: bool) { self.animated = __v; }
}
impl std::fmt::Display for __XlatePartialEmoji {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.id {
            Some(__i) => {
                if self.animated {
                    write!(__f, "<a:{}:{}>", self.name, __i)
                } else {
                    write!(__f, "<:{}:{}>", self.name, __i)
                }
            }
            None => write!(__f, "{}", self.name),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlateSelectDefaultValue {
    id: i64,
    kind: String,
}
#[allow(dead_code)]
impl __XlateSelectDefaultValue {
    pub fn new(id: i64, kind: String) -> Self { Self { id, kind } }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert("type".to_string(), serde_json::Value::String(self.kind.clone()));
        serde_json::Value::Object(__m)
    }
    pub fn get_id(&self) -> i64 { self.id }
    pub fn set_id(&mut self, __v: i64) { self.id = __v; }
    pub fn get_type(&self) -> String { self.kind.clone() }
    pub fn set_type(&mut self, __v: String) { self.kind = __v; }
}

// ---- Button ----
#[allow(dead_code)]
pub struct __XlateButtonInner {
    style: i64,
    label: Option<String>,
    disabled: bool,
    custom_id: Option<String>,
    url: Option<String>,
    emoji: Option<__XlatePartialEmoji>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    sku_id: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateButton(std::rc::Rc<std::cell::RefCell<__XlateButtonInner>>);
#[allow(dead_code)]
impl __XlateButton {
    pub fn new(
        mut style: i64,
        label: Option<String>,
        disabled: bool,
        mut custom_id: Option<String>,
        url: Option<String>,
        emoji: Option<__XlatePartialEmoji>,
        row: Option<i64>,
        sku_id: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        if custom_id.is_some() && (url.is_some() || sku_id.is_some()) {
            __xlate_raise(
                "TypeError",
                "cannot mix both url or sku_id and custom_id with Button".to_string(),
            );
        }
        if url.is_some() && sku_id.is_some() {
            __xlate_raise("TypeError", "cannot mix both url and sku_id".to_string());
        }
        if url.is_none() && sku_id.is_none() && custom_id.is_none() {
            custom_id = Some(__xlate_discord_auto_id());
        }
        if url.is_some() {
            style = 5;
        }
        if sku_id.is_some() {
            style = 6;
        }
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateButtonInner {
            style, label, disabled, custom_id, url, emoji, row,
            rendered_row: None, sku_id, id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(2));
        __m.insert("style".to_string(), serde_json::json!(__b.style));
        __m.insert("disabled".to_string(), serde_json::json!(__b.disabled));
        if let Some(__id) = __b.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__sku) = __b.sku_id {
            if __sku != 0 {
                __m.insert("sku_id".to_string(), serde_json::Value::String(__sku.to_string()));
            }
        }
        if let Some(__label) = &__b.label {
            if !__label.is_empty() {
                __m.insert("label".to_string(), serde_json::Value::String(__label.clone()));
            }
        }
        if let Some(__cid) = &__b.custom_id {
            if !__cid.is_empty() {
                __m.insert("custom_id".to_string(), serde_json::Value::String(__cid.clone()));
            }
        }
        if let Some(__url) = &__b.url {
            if !__url.is_empty() {
                __m.insert("url".to_string(), serde_json::Value::String(__url.clone()));
            }
        }
        if let Some(__emoji) = &__b.emoji {
            __m.insert("emoji".to_string(), __emoji.to_dict());
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_style(&self) -> i64 { self.0.borrow().style }
    pub fn set_style(&self, __v: i64) { self.0.borrow_mut().style = __v; }
    pub fn get_label(&self) -> Option<String> { self.0.borrow().label.clone() }
    pub fn set_label(&self, __v: Option<String>) { self.0.borrow_mut().label = __v; }
    pub fn get_disabled(&self) -> bool { self.0.borrow().disabled }
    pub fn set_disabled(&self, __v: bool) { self.0.borrow_mut().disabled = __v; }
    pub fn get_custom_id(&self) -> Option<String> { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_url(&self) -> Option<String> { self.0.borrow().url.clone() }
    pub fn set_url(&self, __v: Option<String>) { self.0.borrow_mut().url = __v; }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.0.borrow().emoji.clone() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.0.borrow_mut().emoji = __v; }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_sku_id(&self) -> Option<i64> { self.0.borrow().sku_id }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.0.borrow_mut().sku_id = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 1 }
    pub fn get_width(&self) -> i64 { 1 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Button(self) }
}
impl PartialEq for __XlateButton {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.0.borrow();
        write!(
            __f,
            "<Button style={} url={:?} disabled={} label={:?} emoji={:?} row={:?} sku_id={:?} id={:?}>",
            __b.style,
            __b.url,
            if __b.disabled { "True" } else { "False" },
            __b.label,
            __b.emoji.as_ref().map(|__e| __e.to_string()),
            __b.row,
            __b.sku_id,
            __b.id
        )
    }
}

// ---- Select (string / user / role / mentionable / channel) ----
#[allow(dead_code)]
pub struct __XlateSelectInner {
    type_value: i64,
    custom_id: String,
    placeholder: Option<String>,
    min_values: i64,
    max_values: i64,
    disabled: bool,
    required: bool,
    options: Vec<__XlateSelectOption>,
    channel_types: Vec<i64>,
    default_values: Vec<__XlateSelectDefaultValue>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    values: Vec<String>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateSelect(std::rc::Rc<std::cell::RefCell<__XlateSelectInner>>);
#[allow(dead_code)]
impl __XlateSelect {
    pub fn new(
        type_value: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        min_values: i64,
        max_values: i64,
        disabled: bool,
        required: bool,
        options: Vec<__XlateSelectOption>,
        channel_types: Vec<i64>,
        default_values: Vec<__XlateSelectDefaultValue>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        // discord.py Select stores row in a __slots__ attribute,
        // bypassing the Item.row validation (oracle-measured:
        // row=5 / row=-1 construct fine, add_item then errors).
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateSelectInner {
            type_value,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            placeholder, min_values, max_values, disabled, required,
            options, channel_types, default_values, row,
            rendered_row: None, values: Vec::new(), id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __s = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(__s.type_value));
        __m.insert("custom_id".to_string(), serde_json::Value::String(__s.custom_id.clone()));
        __m.insert("min_values".to_string(), serde_json::json!(__s.min_values));
        __m.insert("max_values".to_string(), serde_json::json!(__s.max_values));
        __m.insert("disabled".to_string(), serde_json::json!(__s.disabled));
        __m.insert("required".to_string(), serde_json::json!(__s.required));
        if let Some(__id) = __s.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__s.placeholder {
            if !__ph.is_empty() {
                __m.insert("placeholder".to_string(), serde_json::Value::String(__ph.clone()));
            }
        }
        if !__s.options.is_empty() {
            __m.insert(
                "options".to_string(),
                serde_json::Value::Array(__s.options.iter().map(|__o| __o.to_dict()).collect()),
            );
        }
        if !__s.channel_types.is_empty() {
            __m.insert(
                "channel_types".to_string(),
                serde_json::Value::Array(
                    __s.channel_types.iter().map(|__t| serde_json::json!(__t)).collect(),
                ),
            );
        }
        if !__s.default_values.is_empty() {
            __m.insert(
                "default_values".to_string(),
                serde_json::Value::Array(
                    __s.default_values.iter().map(|__v| __v.to_dict()).collect(),
                ),
            );
        }
        serde_json::Value::Object(__m)
    }
    pub fn append_option(&self, __option: __XlateSelectOption) {
        let mut __s = self.0.borrow_mut();
        if __s.options.len() >= 25 {
            __xlate_raise(
                "ValueError",
                "maximum number of options already provided (25)".to_string(),
            );
        }
        __s.options.push(__option);
    }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_placeholder(&self) -> Option<String> { self.0.borrow().placeholder.clone() }
    pub fn set_placeholder(&self, __v: Option<String>) { self.0.borrow_mut().placeholder = __v; }
    pub fn get_min_values(&self) -> i64 { self.0.borrow().min_values }
    pub fn set_min_values(&self, __v: i64) { self.0.borrow_mut().min_values = __v; }
    pub fn get_max_values(&self) -> i64 { self.0.borrow().max_values }
    pub fn set_max_values(&self, __v: i64) { self.0.borrow_mut().max_values = __v; }
    pub fn get_disabled(&self) -> bool { self.0.borrow().disabled }
    pub fn set_disabled(&self, __v: bool) { self.0.borrow_mut().disabled = __v; }
    pub fn get_required(&self) -> bool { self.0.borrow().required }
    pub fn set_required(&self, __v: bool) { self.0.borrow_mut().required = __v; }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> { self.0.borrow().options.clone() }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) { self.0.borrow_mut().options = __v; }
    pub fn get_channel_types(&self) -> Vec<i64> { self.0.borrow().channel_types.clone() }
    pub fn set_channel_types(&self, __v: Vec<i64>) { self.0.borrow_mut().channel_types = __v; }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    pub fn get_values(&self) -> Vec<String> { self.0.borrow().values.clone() }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) { self.0.borrow_mut().row = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 5 }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Select(self) }
    // discord.py 2.7.1: Select/ChannelSelect/RoleSelect/
    // UserSelect/MentionableSelect are sibling BaseSelect
    // subclasses distinguished by component type value
    // (3/8/6/5/7); none is a subclass of another.
    pub fn is_ui_kind(&self, __kind: &str) -> bool {
        let __t = self.0.borrow().type_value;
        match __kind {
            "Item" | "BaseSelect" => true,
            "Select" => __t == 3,
            "UserSelect" => __t == 5,
            "RoleSelect" => __t == 6,
            "MentionableSelect" => __t == 7,
            "ChannelSelect" => __t == 8,
            _ => false,
        }
    }
}
impl PartialEq for __XlateSelect {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __s = self.0.borrow();
        write!(
            __f,
            "<Select placeholder={:?} min_values={} max_values={} disabled={} id={:?}>",
            __s.placeholder,
            __s.min_values,
            __s.max_values,
            if __s.disabled { "True" } else { "False" },
            __s.id
        )
    }
}

// ---- TextInput ----
#[allow(dead_code)]
pub struct __XlateTextInputInner {
    style: i64,
    label: Option<String>,
    custom_id: String,
    placeholder: Option<String>,
    value: Option<String>,
    required: bool,
    min_length: Option<i64>,
    max_length: Option<i64>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateTextInput(std::rc::Rc<std::cell::RefCell<__XlateTextInputInner>>);
#[allow(dead_code)]
impl __XlateTextInput {
    pub fn new(
        label: Option<String>,
        style: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        default: Option<String>,
        required: bool,
        min_length: Option<i64>,
        max_length: Option<i64>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateTextInputInner {
            style,
            label,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            placeholder,
            value: default,
            required,
            min_length,
            max_length,
            row,
            rendered_row: None,
            id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(4));
        __m.insert("style".to_string(), serde_json::json!(__t.style));
        __m.insert(
            "label".to_string(),
            match &__t.label {
                Some(__l) => serde_json::Value::String(__l.clone()),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("custom_id".to_string(), serde_json::Value::String(__t.custom_id.clone()));
        __m.insert("required".to_string(), serde_json::json!(__t.required));
        if let Some(__id) = __t.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__t.placeholder {
            if !__ph.is_empty() {
                __m.insert("placeholder".to_string(), serde_json::Value::String(__ph.clone()));
            }
        }
        if let Some(__v) = &__t.value {
            if !__v.is_empty() {
                __m.insert("value".to_string(), serde_json::Value::String(__v.clone()));
            }
        }
        if let Some(__min) = __t.min_length {
            if __min != 0 {
                __m.insert("min_length".to_string(), serde_json::json!(__min));
            }
        }
        if let Some(__max) = __t.max_length {
            if __max != 0 {
                __m.insert("max_length".to_string(), serde_json::json!(__max));
            }
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_label(&self) -> Option<String> { self.0.borrow().label.clone() }
    pub fn set_label(&self, __v: Option<String>) { self.0.borrow_mut().label = __v; }
    pub fn get_style(&self) -> i64 { self.0.borrow().style }
    pub fn set_style(&self, __v: i64) { self.0.borrow_mut().style = __v; }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_placeholder(&self) -> Option<String> { self.0.borrow().placeholder.clone() }
    pub fn set_placeholder(&self, __v: Option<String>) { self.0.borrow_mut().placeholder = __v; }
    pub fn get_default(&self) -> Option<String> { self.0.borrow().value.clone() }
    pub fn set_default(&self, __v: Option<String>) { self.0.borrow_mut().value = __v; }
    pub fn get_value(&self) -> Option<String> { self.0.borrow().value.clone() }
    pub fn get_required(&self) -> bool { self.0.borrow().required }
    pub fn set_required(&self, __v: bool) { self.0.borrow_mut().required = __v; }
    pub fn get_min_length(&self) -> Option<i64> { self.0.borrow().min_length }
    pub fn set_min_length(&self, __v: Option<i64>) { self.0.borrow_mut().min_length = __v; }
    pub fn get_max_length(&self) -> Option<i64> { self.0.borrow().max_length }
    pub fn set_max_length(&self, __v: Option<i64>) { self.0.borrow_mut().max_length = __v; }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 5 }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::TextInput(self) }
}
impl PartialEq for __XlateTextInput {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(
            __f,
            "<TextInput label={:?} placeholder={:?} required={} id={:?}>",
            __t.label,
            __t.placeholder,
            if __t.required { "True" } else { "False" },
            __t.id
        )
    }
}

// ---- Components V2 value objects (discord.py 2.7.1 payloads) ----
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateTextDisplay(std::rc::Rc<std::cell::RefCell<(String, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateTextDisplay {
    pub fn new(content: String, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((content, id))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(10));
        __m.insert("content".to_string(), serde_json::Value::String(__t.0.clone()));
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_content(&self) -> String { self.0.borrow().0.clone() }
    pub fn set_content(&self, __v: String) { self.0.borrow_mut().0 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::TextDisplay(self) }
}
impl PartialEq for __XlateTextDisplay {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TextDisplay content={:?}>", self.0.borrow().0)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateSeparator(std::rc::Rc<std::cell::RefCell<(bool, i64, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateSeparator {
    pub fn new(visible: bool, spacing: i64, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((visible, spacing, id))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(14));
        __m.insert("divider".to_string(), serde_json::json!(__t.0));
        __m.insert("spacing".to_string(), serde_json::json!(__t.1));
        if let Some(__id) = __t.2 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_visible(&self) -> bool { self.0.borrow().0 }
    pub fn set_visible(&self, __v: bool) { self.0.borrow_mut().0 = __v; }
    pub fn get_spacing(&self) -> i64 { self.0.borrow().1 }
    pub fn set_spacing(&self, __v: i64) { self.0.borrow_mut().1 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().2 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().2 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Separator(self) }
}
impl PartialEq for __XlateSeparator {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(__f, "<Separator visible={} spacing={}>", __t.0, __t.1)
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlateMediaGalleryItem {
    media: String,
    description: Option<String>,
    spoiler: bool,
}
#[allow(dead_code)]
impl __XlateMediaGalleryItem {
    pub fn new(media: String, description: Option<String>, spoiler: bool) -> Self {
        Self { media, description, spoiler }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __media = serde_json::Map::new();
        __media.insert("url".to_string(), serde_json::Value::String(self.media.clone()));
        let mut __m = serde_json::Map::new();
        __m.insert("media".to_string(), serde_json::Value::Object(__media));
        __m.insert("spoiler".to_string(), serde_json::json!(self.spoiler));
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::Value::String(__d.clone()));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_media(&self) -> String { self.media.clone() }
    pub fn set_media(&mut self, __v: String) { self.media = __v; }
    pub fn get_description(&self) -> Option<String> { self.description.clone() }
    pub fn set_description(&mut self, __v: Option<String>) { self.description = __v; }
    pub fn get_spoiler(&self) -> bool { self.spoiler }
    pub fn set_spoiler(&mut self, __v: bool) { self.spoiler = __v; }
}
impl std::fmt::Display for __XlateMediaGalleryItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGalleryItem media={:?}>", self.media)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateMediaGallery(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateMediaGalleryItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateMediaGallery {
    pub fn new(items: Vec<__XlateMediaGalleryItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((items, id))))
    }
    pub fn add_item(&self, media: String, description: Option<String>, spoiler: bool) -> Self {
        self.0.borrow_mut().0.push(__XlateMediaGalleryItem::new(media, description, spoiler));
        self.clone()
    }
    pub fn append_item(&self, __item: __XlateMediaGalleryItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_items(&self) -> Vec<__XlateMediaGalleryItem> { self.0.borrow().0.clone() }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(12));
        __m.insert(
            "items".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__i| __i.to_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::MediaGallery(self) }
}
impl PartialEq for __XlateMediaGallery {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGallery items={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateActionRow(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateActionRow {
    pub fn new(children: Vec<__XlateUiItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, id))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().0.clone() }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(1));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(
                __t.0.iter().map(|__c| __c.to_component_dict()).collect(),
            ),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::ActionRow(self) }
}
impl PartialEq for __XlateActionRow {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<ActionRow children={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateContainer(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>, bool, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateContainer {
    pub fn new(
        children: Vec<__XlateUiItem>,
        accent: Option<i64>,
        spoiler: bool,
        id: Option<i64>,
    ) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, accent, spoiler, id))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().0.clone() }
    pub fn get_accent_colour(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn get_accent_color(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_accent_colour(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn set_accent_color(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_spoiler(&self) -> bool { self.0.borrow().2 }
    pub fn set_spoiler(&self, __v: bool) { self.0.borrow_mut().2 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().3 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().3 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(17));
        __m.insert(
            "accent_color".to_string(),
            match __t.1 {
                Some(__c) => serde_json::json!(__c),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("spoiler".to_string(), serde_json::json!(__t.2));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(
                __t.0.iter().map(|__c| __c.to_component_dict()).collect(),
            ),
        );
        if let Some(__id) = __t.3 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Container(self) }
}
impl PartialEq for __XlateContainer {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Container children={}>", self.0.borrow().0.len())
    }
}

// ---- Item union (View / Modal children) ----
#[derive(Clone)]
#[allow(dead_code)]
pub enum __XlateUiItem {
    Button(__XlateButton),
    Select(__XlateSelect),
    TextInput(__XlateTextInput),
    TextDisplay(__XlateTextDisplay),
    Separator(__XlateSeparator),
    MediaGallery(__XlateMediaGallery),
    ActionRow(__XlateActionRow),
    Container(__XlateContainer),
}
#[allow(dead_code)]
impl __XlateUiItem {
    pub fn width(&self) -> i64 {
        match self {
            __XlateUiItem::Button(__b) => __b.width(),
            __XlateUiItem::Select(__s) => __s.width(),
            __XlateUiItem::TextInput(__t) => __t.width(),
            __XlateUiItem::TextDisplay(__t) => __t.width(),
            __XlateUiItem::Separator(__t) => __t.width(),
            __XlateUiItem::MediaGallery(__t) => __t.width(),
            __XlateUiItem::ActionRow(__t) => __t.width(),
            __XlateUiItem::Container(__t) => __t.width(),
        }
    }
    pub fn row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_row(),
            __XlateUiItem::Select(__s) => __s.get_row(),
            __XlateUiItem::TextInput(__t) => __t.get_row(),
            _ => None,
        }
    }
    pub fn rendered_row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow().rendered_row,
            __XlateUiItem::Select(__s) => __s.0.borrow().rendered_row,
            __XlateUiItem::TextInput(__t) => __t.0.borrow().rendered_row,
            _ => None,
        }
    }
    pub fn set_rendered_row(&self, __v: Option<i64>) {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::Select(__s) => __s.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::TextInput(__t) => __t.0.borrow_mut().rendered_row = __v,
            _ => {}
        }
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        match self {
            __XlateUiItem::Button(__b) => __b.to_component_dict(),
            __XlateUiItem::Select(__s) => __s.to_component_dict(),
            __XlateUiItem::TextInput(__t) => __t.to_component_dict(),
            __XlateUiItem::TextDisplay(__t) => __t.to_component_dict(),
            __XlateUiItem::Separator(__t) => __t.to_component_dict(),
            __XlateUiItem::MediaGallery(__t) => __t.to_component_dict(),
            __XlateUiItem::ActionRow(__t) => __t.to_component_dict(),
            __XlateUiItem::Container(__t) => __t.to_component_dict(),
        }
    }
    pub fn get_custom_id(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_custom_id(),
            __XlateUiItem::Select(__s) => Some(__s.get_custom_id()),
            __XlateUiItem::TextInput(__t) => Some(__t.get_custom_id()),
            _ => None,
        }
    }
    pub fn get_label(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_label(),
            __XlateUiItem::Select(_) => None,
            __XlateUiItem::TextInput(__t) => __t.get_label(),
            _ => None,
        }
    }
    pub fn get_disabled(&self) -> bool {
        match self {
            __XlateUiItem::Button(__b) => __b.get_disabled(),
            __XlateUiItem::Select(__s) => __s.get_disabled(),
            _ => false,
        }
    }
    pub fn set_disabled(&self, __v: bool) {
        match self {
            __XlateUiItem::Button(__b) => __b.set_disabled(__v),
            __XlateUiItem::Select(__s) => __s.set_disabled(__v),
            _ => {}
        }
    }
    pub fn get_row(&self) -> Option<i64> { self.row() }
    pub fn get_width(&self) -> i64 { self.width() }
    pub fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    pub fn get_default(&self) -> Option<String> { self.get_value() }
    pub fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            _ => None,
        }
    }
    pub fn into_item(self) -> __XlateUiItem { self }
    // isinstance against a discord.ui item class, following
    // the discord.py 2.7.1 hierarchy (every variant is an
    // Item; the select family splits by type value).
    pub fn is_ui_kind(&self, __kind: &str) -> bool {
        match self {
            __XlateUiItem::Button(_) => matches!(__kind, "Button" | "Item"),
            __XlateUiItem::Select(__s) => __s.is_ui_kind(__kind),
            __XlateUiItem::TextInput(_) => matches!(__kind, "TextInput" | "Item"),
            __XlateUiItem::TextDisplay(_) => {
                matches!(__kind, "TextDisplay" | "Item")
            }
            __XlateUiItem::Separator(_) => matches!(__kind, "Separator" | "Item"),
            __XlateUiItem::MediaGallery(_) => {
                matches!(__kind, "MediaGallery" | "Item")
            }
            __XlateUiItem::ActionRow(_) => matches!(__kind, "ActionRow" | "Item"),
            __XlateUiItem::Container(_) => matches!(__kind, "Container" | "Item"),
        }
    }
    // Attribute presence per discord.py 2.7.1 (oracle-checked
    // against constructed components): label only on
    // Button/TextInput, custom_id only on
    // Button/select-family/TextInput, placeholder only on
    // select-family/TextInput, disabled only on
    // Button/select-family, value/default only on TextInput,
    // emoji only on Button; row/width/id on every item.
    pub fn has_ui_attr(&self, __attr: &str) -> bool {
        match __attr {
            "label" => matches!(
                self,
                __XlateUiItem::Button(_) | __XlateUiItem::TextInput(_)
            ),
            "custom_id" => matches!(
                self,
                __XlateUiItem::Button(_)
                    | __XlateUiItem::Select(_)
                    | __XlateUiItem::TextInput(_)
            ),
            "placeholder" => matches!(
                self,
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_)
            ),
            "disabled" => matches!(
                self,
                __XlateUiItem::Button(_) | __XlateUiItem::Select(_)
            ),
            "value" | "default" => {
                matches!(self, __XlateUiItem::TextInput(_))
            }
            "emoji" => matches!(self, __XlateUiItem::Button(_)),
            "row" | "width" | "id" => true,
            _ => false,
        }
    }
}
impl PartialEq for __XlateUiItem {
    fn eq(&self, __other: &Self) -> bool {
        match (self, __other) {
            (__XlateUiItem::Button(__a), __XlateUiItem::Button(__b)) => __a == __b,
            (__XlateUiItem::Select(__a), __XlateUiItem::Select(__b)) => __a == __b,
            (__XlateUiItem::TextInput(__a), __XlateUiItem::TextInput(__b)) => __a == __b,
            (__XlateUiItem::TextDisplay(__a), __XlateUiItem::TextDisplay(__b)) => __a == __b,
            (__XlateUiItem::Separator(__a), __XlateUiItem::Separator(__b)) => __a == __b,
            (__XlateUiItem::MediaGallery(__a), __XlateUiItem::MediaGallery(__b)) => __a == __b,
            (__XlateUiItem::ActionRow(__a), __XlateUiItem::ActionRow(__b)) => __a == __b,
            (__XlateUiItem::Container(__a), __XlateUiItem::Container(__b)) => __a == __b,
            _ => false,
        }
    }
}
impl std::fmt::Debug for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            __XlateUiItem::Button(__b) => write!(__f, "{}", __b),
            __XlateUiItem::Select(__s) => write!(__f, "{}", __s),
            __XlateUiItem::TextInput(__t) => write!(__f, "{}", __t),
            __XlateUiItem::TextDisplay(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Separator(__t) => write!(__f, "{}", __t),
            __XlateUiItem::MediaGallery(__t) => write!(__f, "{}", __t),
            __XlateUiItem::ActionRow(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Container(__t) => write!(__f, "{}", __t),
        }
    }
}

// ---- View / LayoutView ----
#[allow(dead_code)]
pub struct __XlateViewInner {
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    weights: [i64; 5],
    layout: bool,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateView(std::rc::Rc<std::cell::RefCell<__XlateViewInner>>);
#[allow(dead_code)]
impl __XlateView {
    pub fn new(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, false)
    }
    pub fn new_layout(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, true)
    }
    pub fn with_layout(timeout: Option<f64>, layout: bool) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateViewInner {
            timeout,
            children: Vec::new(),
            weights: [0; 5],
            layout,
            stopped: None,
            wait_started: false,
            id: __xlate_discord_auto_id(),
        })))
    }
    // Initial (decorator / class-attribute) children: discord.py
    // computes row weights over children sorted by row (None last,
    // stable), while children order stays definition order.
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
        {
            let mut __v = self.0.borrow_mut();
            if !__v.layout && __items.len() > 25 {
                __xlate_raise(
                    "TypeError",
                    "View cannot have more than 25 children".to_string(),
                );
            }
            if __v.layout && __items.len() > 40 {
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (40)".to_string(),
                );
            }
            __v.children = __items;
        }
        if !self.0.borrow().layout {
            let mut __sorted: Vec<__XlateUiItem> = self.0.borrow().children.clone();
            __sorted.sort_by_key(|__i| __i.row().unwrap_or(i64::MAX));
            for __item in &__sorted {
                self.weights_add(__item);
            }
        }
    }
    pub fn weights_add(&self, __item: &__XlateUiItem) {
        let mut __v = self.0.borrow_mut();
        match __item.row() {
            Some(__r) => {
                // Python list indexing: negative wraps, >=5 IndexError
                // (reachable via Select row, which skips validation).
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if !(0..5).contains(&__idx) {
                    drop(__v);
                    __xlate_raise("IndexError", "list index out of range".to_string());
                }
                let __total = __v.weights[__idx as usize] + __item.width();
                if __total > 5 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        format!("item would not fit at row {} ({} > 5 width)", __r, __total),
                    );
                }
                __v.weights[__idx as usize] = __total;
                drop(__v);
                __item.set_rendered_row(Some(__r));
            }
            None => {
                let mut __found: Option<usize> = None;
                for (__i, __w) in __v.weights.iter().enumerate() {
                    if __w + __item.width() <= 5 {
                        __found = Some(__i);
                        break;
                    }
                }
                match __found {
                    Some(__i) => {
                        __v.weights[__i] += __item.width();
                        drop(__v);
                        __item.set_rendered_row(Some(__i as i64));
                    }
                    None => {
                        drop(__v);
                        __xlate_raise(
                            "ValueError",
                            "could not find open space for item".to_string(),
                        );
                    }
                }
            }
        }
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __v = self.0.borrow();
            if __v.layout {
                if __v.children.len() >= 40 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        "maximum number of children exceeded (40)".to_string(),
                    );
                }
            } else if __v.children.len() >= 25 {
                drop(__v);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item.clone());
        if !self.0.borrow().layout {
            // On weights error discord.py removes the item again.
            let __result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.weights_add(&__item)
            }));
            if let Err(__e) = __result {
                let mut __v = self.0.borrow_mut();
                if let Some(__pos) = __v.children.iter().position(|__c| __c == &__item) {
                    __v.children.remove(__pos);
                }
                drop(__v);
                std::panic::resume_unwind(__e);
            }
        }
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let __removed = {
            let mut __v = self.0.borrow_mut();
            match __v.children.iter().position(|__c| __c == __item) {
                Some(__pos) => {
                    __v.children.remove(__pos);
                    true
                }
                None => false,
            }
        };
        if __removed && !self.0.borrow().layout {
            if let Some(__r) = __item.rendered_row() {
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if (0..5).contains(&__idx) {
                    self.0.borrow_mut().weights[__idx as usize] -= __item.width();
                }
                __item.set_rendered_row(None);
            }
        }
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        let mut __v = self.0.borrow_mut();
        __v.children.clear();
        __v.weights = [0; 5];
        drop(__v);
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    pub fn get_timeout(&self) -> Option<f64> { self.0.borrow().timeout }
    pub fn set_timeout(&self, __v: Option<f64>) { self.0.borrow_mut().timeout = __v; }
    pub fn get_id(&self) -> String { self.0.borrow().id.clone() }
    pub fn to_components(&self) -> serde_json::Value {
        let __v = self.0.borrow();
        if __v.layout {
            return serde_json::Value::Array(
                __v.children.iter().map(|__c| __c.to_component_dict()).collect(),
            );
        }
        let mut __children: Vec<__XlateUiItem> = __v.children.clone();
        drop(__v);
        __children.sort_by_key(|__c| __c.rendered_row().filter(|__r| *__r != 0).unwrap_or(0));
        let mut __out: Vec<serde_json::Value> = Vec::new();
        let mut __cur_row: Option<i64> = None;
        let mut __cur: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            let __row = __child.rendered_row().filter(|__r| *__r != 0).unwrap_or(0);
            if __cur_row != Some(__row) {
                if !__cur.is_empty() {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(std::mem::take(&mut __cur)),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                __cur_row = Some(__row);
            }
            __cur.push(__child.to_component_dict());
        }
        if !__cur.is_empty() {
            let mut __m = serde_json::Map::new();
            __m.insert("type".to_string(), serde_json::json!(1));
            __m.insert("components".to_string(), serde_json::Value::Array(__cur));
            __out.push(serde_json::Value::Object(__m));
        }
        serde_json::Value::Array(__out)
    }
    pub fn stop(&self) {
        let mut __v = self.0.borrow_mut();
        if __v.wait_started && __v.stopped.is_none() {
            __v.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool { self.0.borrow().stopped.is_some() }
    pub fn wait(&self) -> bool {
        // Partial: no transport, so the timeout task discord.py
        // starts on send is modelled by sleeping here. stop() before
        // wait() has no effect, matching discord.py without a
        // running loop future (oracle-measured).
        {
            let mut __v = self.0.borrow_mut();
            if let Some(__done) = __v.stopped {
                return __done;
            }
            __v.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __v = self.0.borrow_mut();
                if __v.stopped.is_none() {
                    __v.stopped = Some(true);
                }
                __v.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateView {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __v = self.0.borrow();
        write!(
            __f,
            "<{} timeout={} children={}>",
            if __v.layout { "LayoutView" } else { "View" },
            match __v.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __v.children.len()
        )
    }
}

// ---- Modal ----
#[allow(dead_code)]
pub struct __XlateModalInner {
    title: String,
    custom_id: String,
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateModal(std::rc::Rc<std::cell::RefCell<__XlateModalInner>>);
#[allow(dead_code)]
impl __XlateModal {
    pub fn new(title: Option<String>, timeout: Option<f64>, custom_id: Option<String>) -> Self {
        let title = match title {
            Some(__t) => __t,
            None => __xlate_raise("ValueError", "Modal must have a title".to_string()),
        };
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateModalInner {
            title,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            timeout,
            children: Vec::new(),
            stopped: None,
            wait_started: false,
            id: __xlate_discord_auto_id(),
        })))
    }
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
        self.0.borrow_mut().children = __items;
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __m = self.0.borrow();
            if __m.children.len() >= 5 {
                drop(__m);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (5)".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __m = self.0.borrow_mut();
        if let Some(__pos) = __m.children.iter().position(|__c| __c == __item) {
            __m.children.remove(__pos);
        }
        drop(__m);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().children.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().children.clone() }
    pub fn get_title(&self) -> String { self.0.borrow().title.clone() }
    pub fn set_title(&self, __v: String) { self.0.borrow_mut().title = __v; }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_timeout(&self) -> Option<f64> { self.0.borrow().timeout }
    pub fn set_timeout(&self, __v: Option<f64>) { self.0.borrow_mut().timeout = __v; }
    pub fn get_id(&self) -> String { self.0.borrow().id.clone() }
    pub fn to_components(&self) -> serde_json::Value {
        let mut __children: Vec<__XlateUiItem> = self.0.borrow().children.clone();
        // key: item._rendered_row or item.row or 0 (stable sort)
        __children.sort_by_key(|__c| {
            __c.rendered_row()
                .filter(|__r| *__r != 0)
                .or_else(|| __c.row())
                .unwrap_or(0)
        });
        let mut __out: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            match __child {
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_) => {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(vec![__child.to_component_dict()]),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                _ => {
                    __out.push(__child.to_component_dict());
                }
            }
        }
        serde_json::Value::Array(__out)
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let (__cid, __title) = {
            let __m = self.0.borrow();
            (__m.custom_id.clone(), __m.title.clone())
        };
        let mut __out = serde_json::Map::new();
        __out.insert("custom_id".to_string(), serde_json::Value::String(__cid));
        __out.insert("title".to_string(), serde_json::Value::String(__title));
        __out.insert("components".to_string(), self.to_components());
        serde_json::Value::Object(__out)
    }
    pub fn stop(&self) {
        let mut __m = self.0.borrow_mut();
        if __m.wait_started && __m.stopped.is_none() {
            __m.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool { self.0.borrow().stopped.is_some() }
    pub fn wait(&self) -> bool {
        {
            let mut __m = self.0.borrow_mut();
            if let Some(__done) = __m.stopped {
                return __done;
            }
            __m.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __m = self.0.borrow_mut();
                if __m.stopped.is_none() {
                    __m.stopped = Some(true);
                }
                __m.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateModal {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __m = self.0.borrow();
        write!(
            __f,
            "<Modal timeout={} children={}>",
            match __m.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __m.children.len()
        )
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// import uuid (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `zoneinfo` has no Rust mapping (core/support/server_assist/features/timed.py:11:0)

// import discord (subset mapped)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/support/server_assist/features/timed.py:15:0)

pub use crate::core::support::server_assist::Feature;
pub use crate::core::support::server_assist::get_settings;
pub use crate::core::support::server_assist::update_settings;

pub use crate::core::support::server_assist::ui::AssistFeatureView;
pub use crate::core::support::server_assist::ui::channel_label;
pub use crate::core::support::server_assist::ui::notice_line;

pub use crate::core::support::server_assist::ui::AssistChannelSelect;
pub use crate::core::support::server_assist::ui::AssistToggleButton;
// UNIMPLEMENTED: project import `core.support.server_assist.ui` has unresolved symbol(s): channel_permission_check, required_field (core/support/server_assist/features/timed.py:18:0)

pub use crate::core::support::messages::ASSIST_MANAGE_REQUIRED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.server_assist.features.timed"))
}

pub const KEY: &str = "timed";

pub const MAX_SCHEDULES: i64 = 10;

pub const MAX_REMINDERS: i64 = 25;

pub fn __data_TIME_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^([01]?\\d|2[0-3]):([0-5]\\d)$"))
}

pub fn __data_RELATIVE_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^(\\d+)\\s*(秒|s|分|m|時間|h|日|d)?$"))
}

pub const REMINDER_MIN_SECONDS: i64 = 30;

pub fn __data_REMINDER_MAX_SECONDS() -> i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| 30 * 24 * 3600)
}

pub const REMINDER_STALE_DAYS: i64 = 7;

pub const CATCHUP_MINUTES: i64 = 2;

pub fn __data_FEATURE() -> &'static Feature {
    static DATA: std::sync::OnceLock<Feature> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Feature::new(KEY.to_string(), "タイマー告知".to_string(), "毎日決まった時刻の告知と、「10分後」などの一回限りのリマインダーを投稿します。".to_string(), 100, "core.support.server_assist.features.timed".to_string()))
}

pub fn parse_time(value: String) -> Option<(i64, i64)> {
    let mut r#match = __data_TIME_RE().fullmatch(&{ let __v = (value).clone(); if !(__v).is_empty() { __v } else { "".to_string() } }.trim().to_string());
    if !((r#match).as_ref().is_some_and(|__x| true)) {
        return { None };
    }
    Some((__xlate_parse_int(&r#match.clone().unwrap().group(1)), __xlate_parse_int(&r#match.clone().unwrap().group(2))))
}

pub fn _normalize(raw: &Value) -> Option<Value> {
    if !((raw.is_object())) {
        return { None };
    }
    let mut time_value = __str_of(&{ let __v = (__get(&raw, "time")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }).trim().to_string();
    if parse_time(time_value).is_none() {
        return { None };
    }
    let mut message = __str_of(&{ let __v = (__get(&raw, "message")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }).trim().to_string();
    if !(!(message).is_empty()) {
        return { None };
    }
    Some(serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&(__str_of(&{ let __v = (__get(&raw, "id")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::to_value(&(__xlate_slice_str(&(__xlate_uuid4()).replace('-', ""), None, Some(8 as i64), None))).unwrap() } }))).unwrap()), (("time").to_string(), serde_json::to_value(&(__xlate_str_pad(&time_value, 5, "0", "zfill"))).unwrap()), (("message").to_string(), serde_json::to_value(&(__xlate_slice_str(&message, None, Some(1500 as i64), None))).unwrap()), (("last_sent").to_string(), serde_json::to_value(&(__str_of(&{ let __v = (__get(&raw, "last_sent")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }))).unwrap())].into_iter().collect()))
}

pub fn parse_relative_time(value: String) -> Option<__XlateTimedelta> {
    let mut r#match = __data_RELATIVE_RE().fullmatch(&{ let __v = (value).clone(); if !(__v).is_empty() { __v } else { "".to_string() } }.trim().to_string());
    if !((r#match).as_ref().is_some_and(|__x| true)) {
        return { None };
    }
    let mut amount = __xlate_parse_int(&r#match.clone().unwrap().group(1));
    let mut unit = { let __v = (r#match.clone().unwrap().group(2)).clone(); if !(__v).is_empty() { __v } else { "分".to_string() } };
    let mut seconds = __xlate_value_binop("*", &serde_json::to_value(&(amount)).unwrap(), &(serde_json::Value::Object(vec![(("秒").to_string(), serde_json::to_value(&(1)).unwrap()), (("s").to_string(), serde_json::to_value(&(1)).unwrap()), (("分").to_string(), serde_json::to_value(&(60)).unwrap()), (("m").to_string(), serde_json::to_value(&(60)).unwrap()), (("時間").to_string(), serde_json::to_value(&(3600)).unwrap()), (("h").to_string(), serde_json::to_value(&(3600)).unwrap()), (("日").to_string(), serde_json::to_value(&(86400)).unwrap()), (("d").to_string(), serde_json::to_value(&(86400)).unwrap())].into_iter().collect())).get(unit.as_str()).unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", unit.as_str()))).clone());
    if !({ let __cmp_0 = seconds; (__xlate_value_compare("<=", &serde_json::to_value(&(REMINDER_MIN_SECONDS)).unwrap(), &__cmp_0)) && (__xlate_value_compare("<=", &__cmp_0, &serde_json::to_value(&(__data_REMINDER_MAX_SECONDS())).unwrap())) }) {
        return { None };
    }
    Some(timedelta())
}

pub fn _parse_due_at(value: &Value) -> Option<__XlateDatetime> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (parsed) escape into enclosing scope (core/support/server_assist/features/timed.py:84:4)
    if parsed.tzinfo.is_none() {
        let mut parsed = parsed.replace();
    }
    parsed
}

pub fn _normalize_reminder(raw: &Value) -> Option<Value> {
    if !((raw.is_object())) {
        return { None };
    }
    let mut message = __str_of(&{ let __v = (__get(&raw, "message")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }).trim().to_string();
    let mut due = _parse_due_at(__get(&raw, "due_at"));
    let mut user_id = (__get(&raw, "user_id")).clone();
    if (!(!(message).is_empty()) || due.is_none() || !(((user_id.is_boolean() || user_id.is_i64() || user_id.is_u64())))) {
        return { None };
    }
    Some(serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&(__str_of(&{ let __v = (__get(&raw, "id")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::to_value(&(__xlate_slice_str(&(__xlate_uuid4()).replace('-', ""), None, Some(8 as i64), None))).unwrap() } }))).unwrap()), (("user_id").to_string(), serde_json::to_value(&({ let __v = &(user_id); if let Some(__b) = __v.as_bool() { __b as i64 } else { __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64) } })).unwrap()), (("channel_id").to_string(), serde_json::to_value(&(if ({ let __v = &(__get(&raw, "channel_id")); ((__v.is_boolean() || __v.is_i64() || __v.is_u64())) }) { (__get(&raw, "channel_id")).clone() } else { { let _ = (()); serde_json::Value::Null } })).unwrap()), (("message").to_string(), serde_json::to_value(&(__xlate_slice_str(&message, None, Some(500 as i64), None))).unwrap()), (("due_at").to_string(), serde_json::to_value(&(due.clone().unwrap().astimezone(__XlateTimezone::utc()).isoformat())).unwrap())].into_iter().collect()))
}

pub fn settings(guild_id: i64) -> Value {
    let mut raw = get_settings(guild_id, KEY.to_string());
    let mut schedules = vec![];
    for item in { let __v = &({ let __v = (__get(&raw, "schedules")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::Array(vec![]) } }); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
        let mut normalized = _normalize(&(item));
        if normalized.is_some() {
            schedules.push(normalized.clone().unwrap().clone());
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut unique = vec![];
    for schedule in schedules.iter().cloned() {
        if seen.contains(&schedule["id"]) {
            continue;
        }
        { seen.insert(schedule["id"]); };
        unique.push(schedule);
    }
    let mut reminders = vec![];
    let mut seen_reminders = std::collections::HashSet::new();
    for item in { let __v = &({ let __v = (__get(&raw, "reminders")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::Array(vec![]) } }); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
        let mut normalized = _normalize_reminder(&(item));
        if (normalized.is_some() && !seen_reminders.contains(&(normalized.clone().unwrap()).get("id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id"))).clone())) {
            { seen_reminders.insert((normalized.clone().unwrap()).get("id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id"))).clone()); };
            reminders.push(normalized.clone().unwrap().clone());
        }
    }
    reminders.sort_by_cached_key(|item| (*item)["due_at"]);
    serde_json::Value::Object(vec![(("enabled").to_string(), serde_json::to_value(&(__truthy(&(__get_or(&raw, "enabled", serde_json::to_value(&(false)).unwrap()))))).unwrap()), (("channel_id").to_string(), serde_json::to_value(&(if ({ let __v = &(__get(&raw, "channel_id")); ((__v.is_boolean() || __v.is_i64() || __v.is_u64())) }) { (__get(&raw, "channel_id")).clone() } else { { let _ = (()); serde_json::Value::Null } })).unwrap()), (("schedules").to_string(), serde_json::to_value(&(__xlate_slice_vec(&unique, None, Some(MAX_SCHEDULES as i64), None))).unwrap()), (("reminders").to_string(), serde_json::to_value(&(__xlate_slice_vec(&reminders, None, Some(MAX_REMINDERS as i64), None))).unwrap())].into_iter().collect())
}

pub async fn _save(guild_id: i64, schedules: Vec<Value>) {
    (update_settings(guild_id, KEY.to_string(), HashMap::from([("schedules".to_string(), serde_json::to_value(&(__xlate_slice_vec(&schedules, None, Some(MAX_SCHEDULES as i64), None))).unwrap())]))).await;
}

pub async fn _save_reminders(guild_id: i64, reminders: Vec<Value>) {
    (update_settings(guild_id, KEY.to_string(), HashMap::from([("reminders".to_string(), serde_json::to_value(&(__xlate_slice_vec(&reminders, None, Some(MAX_REMINDERS as i64), None))).unwrap())]))).await;
}

pub fn due_schedules(current: &Value, now: __XlateDatetime) -> Vec<Value> {
    let mut today = now.date().isoformat();
    let mut now_minutes = now.hour * 60 + now.minute;
    let mut due: Vec<Value> = Vec::new();
    for schedule in { let __v = &(__get_or(&current, "schedules", serde_json::Value::Array(vec![]))); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
        let mut parsed = parse_time(__str_of(&{ let __v = (__get(&schedule, "time")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }));
        if (parsed.is_none() || __xlate_value_compare("==", &(__get(&schedule, "last_sent")).clone(), &serde_json::to_value(&(today)).unwrap())) {
            continue;
        }
        let mut scheduled_minutes = (parsed.clone().unwrap()).0 * 60 + (parsed.clone().unwrap()).1;
        if { let __cmp_1 = now_minutes - scheduled_minutes; (0 <= __cmp_1) && (__cmp_1 <= CATCHUP_MINUTES) } {
            due.push(schedule.clone());
        }
    }
    due
}

pub async fn send_due(guild: &Value, current: &Value, mut now: Option<__XlateDatetime>) {
    if (!(__truthy(&((current).get("enabled").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled"))).clone()))) || __xlate_value_compare("is", &(current).get("channel_id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channel_id"))).clone(), &{ let _ = (()); serde_json::Value::Null })) {
        return;
    }
    now = Some({ let __v = (now).clone(); if (__v).as_ref().is_some_and(|__x| true) { __v.unwrap() } else { if TIMEZONE.is_some() { __XlateDatetime::now(Some(TIMEZONE)) } else { __XlateDatetime::now(None) } } });
    let mut due = due_schedules(current, now.clone().unwrap());
    if !(!(due).is_empty()) {
        return;
    }
    let mut channel = todo!("UNIMPLEMENTED: method `get_channel` has no rule");
    if match channel {} {
        return;
    }
    let mut sent_ids: Vec<String> = Vec::<String>::new();
    for schedule in due.iter().cloned() {
        let mut embed = __XlateEmbed::new(Some("定期告知".to_string()), Some(__str_of(&__xlate_slice_value(&(schedule).get("message").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "message"))).clone(), None, Some(4000 as i64), None))), None, Some(16777215), None);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_4: Option<()> = None;
            let mut __try_pend_5: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_2: u8 = 0;
            let __try_res_3 = __xlate_catch_future((async || -> Option<()> {
                match channel {};
                None
            })()).await;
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
                        if __xlate_exc_matches(&__exc, "discord.Forbidden|discord.HTTPException") {
                            let __h_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                                __data_logger().debug(&format!("タイマー告知を送信できませんでした: guild={}", __str_of(&(guild.get("id").cloned().unwrap_or(serde_json::to_value(&(())).unwrap())))));
                                { __try_jump_2 = 2; return None; }
                                None
                            }));
                            match __h_res_6 {
                                Ok(__hr) => { __try_ret_4 = __hr; }
                                Err(__hp) => { __try_pend_5 = Some(__hp); }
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
                return;
            }
            if __try_jump_2 == 1 { break; } else if __try_jump_2 == 2 { continue; }
        }
        sent_ids.push(__str_of(&__get(&schedule, "id")));
    }
    if !(!(sent_ids).is_empty()) {
        return;
    }
    let mut latest = { let __v = &((settings((guild.get("id").cloned().unwrap_or(serde_json::Value::Null)).as_i64().unwrap())).get("schedules").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "schedules"))).clone()); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.collect::<Vec<_>>();
    let mut changed = false;
    for item in latest.iter().cloned() {
        if (sent_ids.contains(&(__str_of(&__get(&item, "id")))) && __xlate_value_compare("!=", &(__get(&item, "last_sent")).clone(), &serde_json::to_value(&(now.clone().unwrap().date().isoformat())).unwrap())) {
            item["last_sent"] = serde_json::to_value(&(now.clone().unwrap().date().isoformat())).unwrap();
            changed = true;
        }
    }
    if changed {
        (_save((guild.get("id").cloned().unwrap_or(serde_json::Value::Null)).as_i64().unwrap(), latest)).await;
    }
}

pub fn due_reminders(current: &Value, now: __XlateDatetime) -> Vec<Value> {
    let mut due: Vec<Value> = Vec::new();
    for reminder in { let __v = &(__get_or(&current, "reminders", serde_json::Value::Array(vec![]))); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
        let mut parsed = _parse_due_at(__get(&reminder, "due_at"));
        if (parsed.is_some() && parsed.clone().unwrap() <= now) {
            due.push(reminder.clone());
        }
    }
    due
}

pub async fn send_due_reminders(guild: &Value, current: &Value, mut now: Option<__XlateDatetime>) {
    now = Some({ let __v = (now).clone(); if (__v).as_ref().is_some_and(|__x| true) { __v.unwrap() } else { __XlateDatetime::now(Some(__XlateTimezone::utc())) } });
    let mut due = due_reminders(current, now.clone().unwrap());
    if !(!(due).is_empty()) {
        return;
    }
    let mut stale_before = ((now.clone().unwrap() ) - (__XlateTimedelta::from_parts(REMINDER_STALE_DAYS, 0, 0, 0, 0, 0, 0)));
    let mut done_ids: Vec<String> = Vec::<String>::new();
    for reminder in due.iter().cloned() {
        let mut due_at = _parse_due_at(__get(&reminder, "due_at"));
        if (due_at.is_some() && due_at.clone().unwrap() < stale_before) {
            done_ids.push(__str_of(&__get(&reminder, "id")));
            continue;
        }
        let mut channel_id = ({ let __v = (__get(&reminder, "channel_id")).clone(); if __truthy(&(__v)) { __v } else { __get(&current, "channel_id") } }).clone();
        let mut channel = if __truthy(&(channel_id)) { todo!("UNIMPLEMENTED: method `get_channel` has no rule") } else { () };
        if channel.is_none() {
            continue;
        }
        let mut embed = __XlateEmbed::new(Some("リマインダー".to_string()), Some(__xlate_slice_str(&__str_of(&{ let __v = (__get(&reminder, "message")).clone(); if __truthy(&(__v)) { (__v).clone() } else { serde_json::Value::String(("").to_string()) } }), None, Some(4000 as i64), None)), None, Some(16777215), None);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_9: Option<()> = None;
            let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_7: u8 = 0;
            let __try_res_8 = __xlate_catch_future((async || -> Option<()> {
                (channel.send()).await;
                None
            })()).await;
            match __try_res_8 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_9 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "discord.Forbidden|discord.HTTPException") {
                            let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                                __data_logger().debug(&format!("リマインダーを送信できませんでした: guild={}", __str_of(&(guild.get("id").cloned().unwrap_or(serde_json::to_value(&(())).unwrap())))));
                                { __try_jump_7 = 2; return None; }
                                None
                            }));
                            match __h_res_11 {
                                Ok(__hr) => { __try_ret_9 = __hr; }
                                Err(__hp) => { __try_pend_10 = Some(__hp); }
                            }
                        } else {
                            __try_pend_10 = Some(__payload);
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_10 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_9 {
                return;
            }
            if __try_jump_7 == 1 { break; } else if __try_jump_7 == 2 { continue; }
        }
        done_ids.push(__str_of(&__get(&reminder, "id")));
    }
    if !(!(done_ids).is_empty()) {
        return;
    }
    let mut latest = { let __v = &((settings((guild.get("id").cloned().unwrap_or(serde_json::Value::Null)).as_i64().unwrap())).get("reminders").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reminders"))).clone()); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.collect::<Vec<_>>();
    let mut remaining = latest.iter().filter(|item| !done_ids.contains(&(__str_of(&__get(&(**item), "id"))))).map(|item| ((*item)).clone()).collect::<Vec<_>>();
    if ((remaining).len() as i64) != ((latest).len() as i64) {
        (_save_reminders((guild.get("id").cloned().unwrap_or(serde_json::Value::Null)).as_i64().unwrap(), remaining)).await;
    }
}

pub async fn _runner(cog: &Value) {
    todo!("UNIMPLEMENTED: method `wait_until_ready` has no rule");
    while true {
        let mut now = if TIMEZONE.is_some() { __XlateDatetime::now(Some(TIMEZONE)) } else { __XlateDatetime::now(None) };
        for guild in { let __v = &({ let __v = (cog.get("bot").cloned().unwrap_or(serde_json::Value::Null).get("guilds").cloned().unwrap_or(serde_json::to_value(&(serde_json::Value::Array(Vec::new()))).unwrap())).clone(); if __truthy(&(__v)) { __v } else { serde_json::Value::Array(vec![]) } }); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.collect::<Vec<_>>().iter().cloned() {
            let mut current = settings((guild.get("id").cloned().unwrap_or(serde_json::Value::Null)).as_i64().unwrap());
            if __truthy(&((current).get("enabled").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "enabled"))).clone())) {
                (send_due(&(guild), &(current), Some(now))).await;
            }
            if __truthy(&((current).get("reminders").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reminders"))).clone())) {
                (send_due_reminders(&(guild), &(current), { None })).await;
            }
        }
        todo!("UNIMPLEMENTED: `asyncio.sleep()` requires an async runtime (tokio/async-std) and is unsupported");
    }
}

pub fn start_tasks(cog: &Value) {
    let mut task = todo!("UNIMPLEMENTED: `asyncio.create_task()` requires an async runtime (tokio/async-std) and is unsupported");
    { let __v = { let _ = (match task {}); serde_json::Value::Null }; if let Some(__a) = (cog.get("_feature_tasks").cloned().unwrap_or(serde_json::to_value(&(serde_json::Value::Array(Vec::new()))).unwrap())).as_array_mut() { __a.push(__v); } else { __xlate_raise("AttributeError", "'Value' object has no attribute 'append'".to_string()); } };
}

// UNIMPLEMENTED: class TimedScheduleSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/server_assist/features/timed.py:268:0)

#[derive(Clone)]
pub struct TimedAddButton {
    pub __base: __XlateButton,
}
impl TimedAddButton {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None) } }
    pub fn new() -> Self {
        let __base: __XlateButton = __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = { let __ui_12 = Some("告知を追加".to_string()); let __ui_13 = 3i64; let __ui_14 = Some(2); __XlateButton::new(__ui_13, __ui_12, false, None, None, None, __ui_14, None, None) };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn get_label(&self) -> Option<String> { self.__base.get_label() }
    pub fn set_label(&self, __v: Option<String>) { self.__base.set_label(__v) }
    pub fn get_custom_id(&self) -> Option<String> { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.__base.set_custom_id(__v) }
    pub fn get_url(&self) -> Option<String> { self.__base.get_url() }
    pub fn set_url(&self, __v: Option<String>) { self.__base.set_url(__v) }
    pub fn get_style(&self) -> i64 { self.__base.get_style() }
    pub fn set_style(&self, __v: i64) { self.__base.set_style(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.__base.get_emoji() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.__base.set_emoji(__v) }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_sku_id(&self) -> Option<i64> { self.__base.get_sku_id() }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.__base.set_sku_id(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:295:4)
}

#[derive(Clone)]
pub struct TimedEditButton {
    pub __base: __XlateButton,
}
impl TimedEditButton {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None) } }
    pub fn new() -> Self {
        let __base: __XlateButton = __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = { let __ui_15 = Some("編集".to_string()); let __ui_16 = 1i64; let __ui_17 = Some(2); __XlateButton::new(__ui_16, __ui_15, false, None, None, None, __ui_17, None, None) };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn get_label(&self) -> Option<String> { self.__base.get_label() }
    pub fn set_label(&self, __v: Option<String>) { self.__base.set_label(__v) }
    pub fn get_custom_id(&self) -> Option<String> { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.__base.set_custom_id(__v) }
    pub fn get_url(&self) -> Option<String> { self.__base.get_url() }
    pub fn set_url(&self, __v: Option<String>) { self.__base.set_url(__v) }
    pub fn get_style(&self) -> i64 { self.__base.get_style() }
    pub fn set_style(&self, __v: i64) { self.__base.set_style(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.__base.get_emoji() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.__base.set_emoji(__v) }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_sku_id(&self) -> Option<i64> { self.__base.get_sku_id() }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.__base.set_sku_id(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:312:4)
}

#[derive(Clone)]
pub struct TimedDeleteButton {
    pub __base: __XlateButton,
}
impl TimedDeleteButton {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None) } }
    pub fn new() -> Self {
        let __base: __XlateButton = __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = { let __ui_18 = Some("削除".to_string()); let __ui_19 = 4i64; let __ui_20 = Some(2); __XlateButton::new(__ui_19, __ui_18, false, None, None, None, __ui_20, None, None) };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn get_label(&self) -> Option<String> { self.__base.get_label() }
    pub fn set_label(&self, __v: Option<String>) { self.__base.set_label(__v) }
    pub fn get_custom_id(&self) -> Option<String> { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.__base.set_custom_id(__v) }
    pub fn get_url(&self) -> Option<String> { self.__base.get_url() }
    pub fn set_url(&self, __v: Option<String>) { self.__base.set_url(__v) }
    pub fn get_style(&self) -> i64 { self.__base.get_style() }
    pub fn set_style(&self, __v: i64) { self.__base.set_style(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.__base.get_emoji() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.__base.set_emoji(__v) }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_sku_id(&self) -> Option<i64> { self.__base.get_sku_id() }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.__base.set_sku_id(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:328:4)
}

// UNIMPLEMENTED: class TimedModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:345:0)

// UNIMPLEMENTED: class ReminderModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/server_assist/features/timed.py:409:0)

#[derive(Clone)]
pub struct ReminderAddButton {
    pub __base: __XlateButton,
}
impl ReminderAddButton {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None) } }
    pub fn new() -> Self {
        let __base: __XlateButton = __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = { let __ui_21 = Some("リマインダーを追加".to_string()); let __ui_22 = 3i64; let __ui_23 = Some(3); __XlateButton::new(__ui_22, __ui_21, false, None, None, None, __ui_23, None, None) };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn get_label(&self) -> Option<String> { self.__base.get_label() }
    pub fn set_label(&self, __v: Option<String>) { self.__base.set_label(__v) }
    pub fn get_custom_id(&self) -> Option<String> { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.__base.set_custom_id(__v) }
    pub fn get_url(&self) -> Option<String> { self.__base.get_url() }
    pub fn set_url(&self, __v: Option<String>) { self.__base.set_url(__v) }
    pub fn get_style(&self) -> i64 { self.__base.get_style() }
    pub fn set_style(&self, __v: i64) { self.__base.set_style(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.__base.get_emoji() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.__base.set_emoji(__v) }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_sku_id(&self) -> Option<i64> { self.__base.get_sku_id() }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.__base.set_sku_id(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:464:4)
}

#[derive(Clone)]
pub struct ReminderDeleteSelect {
    pub __base: __XlateSelect,
    pub cog: Value,
    pub guild_id: i64,
}
impl ReminderDeleteSelect {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateSelect::new(3i64, None, None, 1i64, 1i64, false, true, Vec::new(), Vec::new(), Vec::new(), None, None), cog: serde_json::Value::Null, guild_id: 0i64 } }
    pub fn new(cog: &Value, guild_id: i64, reminders: Vec<Value>) -> Self {
        let __base: __XlateSelect = __XlateSelect::new(3i64, None, None, 1i64, 1i64, false, true, Vec::new(), Vec::new(), Vec::new(), None, None);
        let mut __this = Self { __base, cog: serde_json::Value::Null, guild_id: 0i64 };
        __this.cog = cog.clone();
        __this.guild_id = guild_id;
        let mut options = vec![];
        for reminder in reminders.iter().cloned() {
            let mut due = _parse_due_at(__get(&reminder, "due_at"));
            let mut display = if (due.is_some() && TIMEZONE.is_some()) { Some(due.clone().unwrap().astimezone(TIMEZONE)) } else { due };
            let mut when = if display.is_some() { display.strftime("%m/%d %H:%M") } else { "?" };
            options.push(__XlateSelectOption::new(__xlate_slice_str(&format!("{} — {}", when, __str_of(&__xlate_slice_value(&(reminder).get("message").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "message"))).clone(), None, Some(40 as i64), None))), None, Some(100 as i64), None), __str_of(&(reminder).get("id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id"))).clone()), Some(__xlate_slice_str(&format!("登録者: {}", __str_of(&(reminder).get("user_id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_id"))).clone())), None, Some(100 as i64), None)), None, false));
        }
        __this.__base = todo!("UNIMPLEMENTED: discord.ui.Select keyword 'options' type is not provable");
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn append_option(&self, __opt: __XlateSelectOption) { self.__base.append_option(__opt) }
    pub fn get_custom_id(&self) -> String { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: String) { self.__base.set_custom_id(__v) }
    pub fn get_placeholder(&self) -> Option<String> { self.__base.get_placeholder() }
    pub fn set_placeholder(&self, __v: Option<String>) { self.__base.set_placeholder(__v) }
    pub fn get_min_values(&self) -> i64 { self.__base.get_min_values() }
    pub fn set_min_values(&self, __v: i64) { self.__base.set_min_values(__v) }
    pub fn get_max_values(&self) -> i64 { self.__base.get_max_values() }
    pub fn set_max_values(&self, __v: i64) { self.__base.set_max_values(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_required(&self) -> bool { self.__base.get_required() }
    pub fn set_required(&self, __v: bool) { self.__base.set_required(__v) }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> { self.__base.get_options() }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) { self.__base.set_options(__v) }
    pub fn get_channel_types(&self) -> Vec<i64> { self.__base.get_channel_types() }
    pub fn set_channel_types(&self, __v: Vec<i64>) { self.__base.set_channel_types(__v) }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> { self.__base.get_default_values() }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) { self.__base.set_default_values(__v) }
    pub fn get_values(&self) -> Vec<String> { self.__base.get_values() }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:491:4)
}

#[derive(Clone)]
pub struct ReminderDeleteView {
    pub __base: __XlateView,
}
impl ReminderDeleteView {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateView::new(Some(180.0f64)) } }
    pub fn new(cog: &Value, guild_id: i64, reminders: Vec<Value>) -> Self {
        let __base: __XlateView = __XlateView::new(Some(180.0f64));
        let mut __this = Self { __base };
        __this.__base = { let __ui_25 = Some(300 as f64); __XlateView::new(__ui_25) };
        __this.clone().add_item(ReminderDeleteSelect::new(&(cog), guild_id, reminders).into_item());
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self { self.__base.add_item(__item); self.clone() }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self { self.__base.remove_item(__item); self.clone() }
    pub fn clear_items(&self) -> Self { self.__base.clear_items(); self.clone() }
    pub fn to_components(&self) -> serde_json::Value { self.__base.to_components() }
    pub fn stop(&self) { self.__base.stop() }
    pub fn is_finished(&self) -> bool { self.__base.is_finished() }
    pub fn wait(&self) -> bool { self.__base.wait() }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.__base.get_children() }
    pub fn get_timeout(&self) -> Option<f64> { self.__base.get_timeout() }
    pub fn set_timeout(&self, __v: Option<f64>) { self.__base.set_timeout(__v) }
    pub fn get_id(&self) -> String { self.__base.get_id() }
}

#[derive(Clone)]
pub struct ReminderDeleteButton {
    pub __base: __XlateButton,
}
impl ReminderDeleteButton {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateButton::new(2i64, None, false, None, None, None, None, None, None) } }
    pub fn new() -> Self {
        let __base: __XlateButton = __XlateButton::new(2i64, None, false, None, None, None, None, None, None);
        let mut __this = Self { __base };
        __this.__base = { let __ui_26 = Some("リマインダーを削除".to_string()); let __ui_27 = 4i64; let __ui_28 = Some(3); __XlateButton::new(__ui_27, __ui_26, false, None, None, None, __ui_28, None, None) };
        __this
    }
    pub fn to_component_dict(&self) -> serde_json::Value { self.__base.to_component_dict() }
    pub fn into_item(&self) -> __XlateUiItem { self.__base.clone().into_item() }
    pub fn get_label(&self) -> Option<String> { self.__base.get_label() }
    pub fn set_label(&self, __v: Option<String>) { self.__base.set_label(__v) }
    pub fn get_custom_id(&self) -> Option<String> { self.__base.get_custom_id() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.__base.set_custom_id(__v) }
    pub fn get_url(&self) -> Option<String> { self.__base.get_url() }
    pub fn set_url(&self, __v: Option<String>) { self.__base.set_url(__v) }
    pub fn get_style(&self) -> i64 { self.__base.get_style() }
    pub fn set_style(&self, __v: i64) { self.__base.set_style(__v) }
    pub fn get_disabled(&self) -> bool { self.__base.get_disabled() }
    pub fn set_disabled(&self, __v: bool) { self.__base.set_disabled(__v) }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.__base.get_emoji() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.__base.set_emoji(__v) }
    pub fn get_row(&self) -> Option<i64> { self.__base.get_row() }
    pub fn set_row(&self, __v: Option<i64>) { self.__base.set_row(__v) }
    pub fn get_sku_id(&self) -> Option<i64> { self.__base.get_sku_id() }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.__base.set_sku_id(__v) }
    pub fn get_id(&self) -> Option<i64> { self.__base.get_id() }
    pub fn set_id(&self, __v: Option<i64>) { self.__base.set_id(__v) }
    pub fn get_width(&self) -> i64 { self.__base.get_width() }
    // UNIMPLEMENTED: function `callback` has unannotated parameter(s): interaction (core/support/server_assist/features/timed.py:517:4)
}

// UNIMPLEMENTED: class TimedSettingsView: inheritance from AssistFeatureView is not supported in v1 (core/support/server_assist/features/timed.py:529:0)

pub fn build_view(cog: &Value, guild_id: i64) -> TimedSettingsView {
    TimedSettingsView::new(cog, guild_id)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_30: Option<()> = None;
            let mut __try_pend_31: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_29 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                let mut TIMEZONE = ZoneInfo(std::env::var(&"TIMED_TIMEZONE").unwrap_or_else(|_| "Asia/Tokyo".to_string()));
                None
            }));
            match __try_res_29 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_30 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ZoneInfoNotFoundError") {
                            let __h_res_32 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                                let mut TIMEZONE = ();
                                None
                            }));
                            match __h_res_32 {
                                Ok(__hr) => { __try_ret_30 = __hr; }
                                Err(__hp) => { __try_pend_31 = Some(__hp); }
                            }
                        } else {
                            __try_pend_31 = Some(__payload);
                        }
                    } else {
                        __try_pend_31 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_31 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_30 {
                return;
            }
        }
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
